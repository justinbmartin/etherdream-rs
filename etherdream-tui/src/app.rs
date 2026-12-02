use std::collections::HashMap;
use std::net::IpAddr;

use etherdream_util::scene;
use tokio::sync::mpsc;

use crate::discovery;
use crate::scenes;
use crate::sequencer::Sequencer;
use crate::tracks;

#[derive( Debug )]
pub enum Action {
  Back,
  Connect,
  Disconnect,
  Play( tracks::TrackId ),
  SelectDevice( IpAddr ),
  Stop
}

#[derive( Clone, Copy, Debug, Eq, Hash, PartialEq )]
pub enum SceneId {
  DevicesList,
  DevicesView
}

// - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - -  State

pub struct State {
  // The currently selected device.
  current_device_id: Option<IpAddr>,
  // A registry of all devices that have been discovered, by IP address.
  device_info_map: HashMap<IpAddr,etherdream::DeviceInfo>,
  // Integer that is bumped each time a device is registered. Used for cache
  // invalidation by scene views.
  devices_version: usize,
  // Channel that receives new devices from the etherdream discovery service.
  discovery_rx: mpsc::Receiver<discovery::Broadcast>,
  // A map of active sequencers, using the device's IP address as key.
  sequencers: HashMap<IpAddr,Sequencer<tracks::Track>>
}

impl State {
  pub fn new( discovery_rx: mpsc::Receiver<discovery::Broadcast> ) -> Self {
    Self{
      current_device_id: None,
      device_info_map: HashMap::new(),
      devices_version: 0,
      discovery_rx,
      sequencers: HashMap::new()
    }
  }

  /// Returns an immutable reference to the `State`s registered devices.
  pub fn devices( &self ) -> &HashMap<IpAddr,etherdream::DeviceInfo> { &self.device_info_map }

  /// Returns the version of the `HashMap` returned back from `Self::devices`.
  pub fn devices_version( &self ) -> usize { self.devices_version }

  /// Returns an immutable reference to the currently selected device info
  pub fn current_device( &self ) -> Option<&etherdream::DeviceInfo> {
    self.current_device_id.as_ref().and_then(| addr | self.device_info_map.get( addr ) )
  }

  /// Returns an immutable reference to the currently selected sequencer
  pub fn current_sequencer( &self ) -> Option<&Sequencer<tracks::Track>> {
    self.current_device_id.as_ref().and_then(| addr | self.sequencers.get( addr ) )
  }

  /// Returns the `Sequencer` associated with `ip`.
  pub fn sequencer( &self, ip: &IpAddr ) -> Option<&Sequencer<tracks::Track>> {
    self.sequencers.get( ip )
  }

  /// Registers a device from the registry into the `DeviceMap` by `address`.
  fn register_device( &mut self, info: etherdream::DeviceInfo ) {
    self.device_info_map.insert( info.ip(), info );
    self.devices_version = self.devices_version.saturating_add( 1 );
  }
}

impl scene::SceneController for State {
  type Action = Action;
  type SceneId = SceneId;

  async fn invoke( &mut self, action: Action ) -> scene::SceneEvent<Self::SceneId> {
    match action {
      Action::Back => {
        scene::SceneEvent::Pop
      }
      Action::Connect => {
        if let Some( device_info ) = self.current_device() {
          match etherdream::connect( *device_info ).await {
            Ok( client ) => {
              let sequencer = Sequencer::new( client, tracks::TRACKS.clone() );
              self.sequencers.insert( device_info.ip(), sequencer );
            }
            Err( _err ) => {
              //Err( err )
            }
          }
        }

        scene::SceneEvent::None
      }
      Action::Disconnect => {
        if let Some( device ) = self.current_device() && let Some( sequencer ) = self.sequencers.remove( &device.ip() ) {
          let _ = sequencer.into_client().await;
        }

        scene::SceneEvent::None
      }
      Action::Play( track_id ) => {
        if let Some( sequencer ) = current_sequencer_mut( self ) {
          sequencer.play( track_id ).await;
        }

        scene::SceneEvent::None
      }
      Action::SelectDevice( device_id ) => {
        self.current_device_id = Some( device_id );
        scene::SceneEvent::Push( SceneId::DevicesView )
      }
      Action::Stop => {
        if let Some( sequencer ) = current_sequencer_mut( self ) {
          sequencer.stop().await;
        }

        scene::SceneEvent::None
      }
    }
  }

  async fn on_update( &mut self ) {
    if let Ok( broadcast ) = self.discovery_rx.try_recv() {
      self.register_device( *broadcast.device_info() );
    }
  }
}

fn current_sequencer_mut( state: &mut State ) -> Option<&mut Sequencer<tracks::Track>> {
  state.current_device_id.as_mut().and_then(| addr | state.sequencers.get_mut( addr ) )
}

// - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - Scene Definition

pub fn build( discovery_rx: mpsc::Receiver<discovery::Broadcast> ) -> Result<( scene::Foreground<State>, scene::Background<State> ),scene::BuilderError> {
  let state = State::new( discovery_rx );

  scene::Builder::new()
    .add_scene( SceneId::DevicesList, Box::new( scenes::DevicesListScene::new() ) )
    .add_scene( SceneId::DevicesView, Box::new( scenes::DevicesViewScene::new() ) )
    .set_default_scene( SceneId::DevicesList )
    .build( state )
}