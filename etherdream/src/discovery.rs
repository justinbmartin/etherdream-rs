//! Discovery: Tools to discover Etherdream devices on a network.
use std::collections::HashMap;
use std::future::IntoFuture;
use std::io;
use std::net::{ IpAddr, Ipv4Addr, SocketAddr };
use std::pin::Pin;
use std::sync::Arc;
use std::time::Instant;

use futures::stream::StreamExt;
use tokio::net::UdpSocket;
use tokio::sync::{ mpsc, RwLock, RwLockReadGuard, RwLockWriteGuard };
use tokio::task::{ JoinError, JoinHandle };
use tokio_util::bytes::BytesMut;
use tokio_util::codec::Decoder;
use tokio_util::sync::CancellationToken;
use tokio_util::udp::UdpFramed;

use crate::device_info::DeviceInfo;
use crate::protocol;

// - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - -  Broadcast

#[derive( Clone, Copy )]
pub struct Broadcast {
  device_info: DeviceInfo,
  inserted_at: Instant,
  state: protocol::State,
  updated_at: Instant
}

impl Broadcast {
  // Creates a new `Broadcast` instance.
  fn new( device_info: DeviceInfo, state: protocol::State ) -> Self {
    Self{ device_info, inserted_at: Instant::now(), state, updated_at: Instant::now() }
  }

  pub fn device_info( &self ) -> &DeviceInfo { &self.device_info }
  pub fn inserted_at( &self ) -> &Instant { &self.inserted_at }
  pub fn state( &self ) -> &protocol::State { &self.state }
  pub fn updated_at( &self ) -> &Instant { &self.updated_at }
}

// - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - -  Builder

pub struct Discovery {
  address: SocketAddr,
  notifier: Option<mpsc::Sender<Broadcast>>,
  registry: Registry
}

impl Default for Discovery {
  fn default() -> Self {
    Self::with_registry( Registry::default() )
  }
}

impl Discovery {
  /// Creates a `Discovery` service builder with a user-provided device registry.
  pub fn with_registry( registry: Registry ) -> Self {
    Self{
      address: SocketAddr::new( IpAddr::V4( Ipv4Addr::UNSPECIFIED ), protocol::BROADCAST_PORT ),
      notifier: None,
      registry
    }
  }

  /// Assign a custom socket address that the `Discovery` server will listen
  /// for Etherdream broadcast messages from. Useful for testing.
  pub fn address( mut self, address: SocketAddr ) -> Self {
    self.address = address;
    self
  }

  /// Assign a channel that will receive a message for each unique device
  /// discovered.
  pub fn notify( mut self, notifier: mpsc::Sender<Broadcast> ) -> Self {
    self.notifier = Some( notifier );
    self
  }

  /// Starts the discovery service and waits until it stops.
  pub async fn listen( self ) -> Result<(),io::Error> {
    let service = self.service().await?;
    Ok( service.await? )
  }

  /// Starts the `Discovery` task asynchronously, returning a `Service` that
  /// can be used to manage the discovery process.
  pub async fn service( self ) -> Result<Service,io::Error> {
    let shutdown_token = CancellationToken::new();
    let socket = UdpSocket::bind( self.address ).await?;
    let local_addr = socket.local_addr()?;

    let handle = tokio::spawn({
      let registry = self.registry.clone();
      let shutdown_token = shutdown_token.child_token();

      async move { shutdown_token.run_until_cancelled(
        do_listen( socket, registry, self.notifier ) ).await;
      }
    });

    Ok( Service{
      address: local_addr,
      handle: Some( handle ),
      registry: self.registry,
      shutdown_token
    })
  }
}

// - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - -  Service

pub struct Service {
  // The local socket address that the discovery service is listening on.
  address: SocketAddr,
  // The tokio handle that owns the discovery task.
  handle: Option<JoinHandle<()>>,
  // The device registry that all found devices are recorded.
  registry: Registry,
  // The cancellation token used to shut down the service.
  shutdown_token: CancellationToken
}

impl Service {
  /// Returns the local socket address that the service is bound to.
  pub fn address( &self ) -> &SocketAddr { &self.address }

  /// Returns a reference to the services device registry.
  pub fn registry( &self ) -> &Registry { &self.registry }

  /// Shuts down the discovery service and consumes `self`.
  pub fn shutdown( self ) { self.shutdown_token.cancel(); }
}

impl Drop for Service {
  fn drop( &mut self ) {
    if self.handle.is_some() {
      self.shutdown_token.cancel();
    }
  }
}

impl IntoFuture for Service {
  type Output = Result<(),JoinError>;
  type IntoFuture = Pin<Box<dyn Future<Output = Self::Output> + Send>>;

  fn into_future( mut self ) -> Self::IntoFuture {
    let handle = self.handle.take();

    Box::pin( async move {
      match handle {
        Some( handle ) => handle.await,
        None => unreachable!( "The discovery service handle was dropped before the service was awaited." )
      }
    })
  }
}

// - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - Registry

#[derive( Default )]
pub struct Registry {
  inner: Arc<RwLock<HashMap<SocketAddr,Broadcast>>>
}

impl Registry {
  /// Returns a read-only guard of the device registry, blocking the current
  /// thread. This function will panic if called from an async context.
  pub fn blocking_read( &'_ self ) -> RwLockReadGuard<'_,HashMap<SocketAddr,Broadcast>> {
    self.inner.blocking_read()
  }

  /// Returns a read-only guard of the device registry.
  pub async fn read( &'_ self ) -> RwLockReadGuard<'_,HashMap<SocketAddr,Broadcast>> {
    self.inner.read().await
  }

  // Private module-helper used to modify the device registry.
  async fn write( &'_ self ) -> RwLockWriteGuard<'_,HashMap<SocketAddr,Broadcast>> {
    self.inner.write().await
  }
}

impl Clone for Registry {
  fn clone( &self ) -> Self {
    Self{ inner: self.inner.clone() }
  }
}

// - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - Listen Handler

async fn do_listen( socket: UdpSocket, registry: Registry, notifier: Option<mpsc::Sender<Broadcast>> )
  -> Result<(),io::Error>
{
  let mut framed = UdpFramed::new( socket, BroadcastDecoder{} );

  loop {
    if let Some( frame ) = framed.next().await {
      match frame {
        Ok( ( ( intrinsics, state ), address ) ) => {
          let mut registry = registry.write().await;

          if let Some( broadcast ) = registry.get_mut( &address ) {
            broadcast.updated_at = Instant::now();
            broadcast.state = state;
          } else {
            let client_addr = SocketAddr::new( address.ip(), protocol::CLIENT_PORT );
            let device_info = DeviceInfo::new( client_addr, intrinsics );

            let broadcast = Broadcast::new( device_info, state );
            registry.insert( address, broadcast );

            if let Some( notifier ) = notifier.as_ref() {
              let _ = notifier.send( broadcast ).await;
            }
          }
        }
        Err( e ) => {
          eprintln!( "Error receiving discovery broadcast: {}", e );
        }
      }
    }
  }
}

// - - - - - - - - - - - - - - - - - - - - - - - - - - - - -  Broadcast Decoder

struct BroadcastDecoder;

impl Decoder for BroadcastDecoder {
  type Item = ( protocol::Intrinsics, protocol::State );
  type Error = io::Error;

  fn decode( &mut self, buf: &mut BytesMut ) -> Result<Option<Self::Item>, Self::Error> {
    if buf.len() < protocol::BROADCAST_BYTES_SIZE {
      Ok( None )
    } else {
      let broadcast_bytes = buf.split_to( protocol::BROADCAST_BYTES_SIZE );

      let intrinsics = protocol::Intrinsics::from_bytes( &broadcast_bytes[..protocol::INTRINSIC_BYTES_SIZE] );
      let state = protocol::State::from_bytes( &broadcast_bytes[protocol::INTRINSIC_BYTES_SIZE..] );
      Ok( Some( ( intrinsics, state ) ) )
    }
  }
}