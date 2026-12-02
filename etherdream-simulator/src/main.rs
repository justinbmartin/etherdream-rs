//! Simulator command-line application.
use std::env;
use std::io;
use std::net::{ IpAddr, Ipv4Addr, SocketAddr };

use clap::{ Arg, Command };
use crossterm::event::KeyEvent;
use etherdream::protocol;
use etherdream_simulator as simulator;
use etherdream_util::scene;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use tokio::signal;
use tokio::task;
use tokio_util::sync::CancellationToken;

#[tokio::main]
async fn main() -> Result<(),String> {
  let matches = Command::new( clap::crate_name!() )
    .version( clap::crate_version!() )
    .author( clap::crate_authors!() )
    .about( clap::crate_description!() )
    .args([
      Arg::new( "host" )
        .default_value( Ipv4Addr::LOCALHOST.to_string() )
        .help( "The IPv4 address the simulator will communicate on." )
        .long( "host" )
        .value_parser( clap::value_parser!( Ipv4Addr ) ),
      Arg::new( "port" )
        .default_value( protocol::CLIENT_PORT.to_string() )
        .help( "The port that the simulator will communicate on." )
        .long( "port" )
        .value_parser( clap::value_parser!( u16 ) ),
      Arg::new( "capacity" )
        .default_value( simulator::DEFAULT_POINT_BUFFER_CAPACITY.to_string() )
        .help( "The capacity of the simulator's point buffer." )
        .long( "capacity" )
        .value_parser( clap::value_parser!( u16 ) )
    ])
    .get_matches();

  let rt = tokio::runtime::Builder::new_multi_thread()
    .enable_all()
    .thread_name( "background" )
    .build()
    .map_err( |e| format!( "Failed to build Tokio run-time: {}", e ) )?;

  let cancellation_token = CancellationToken::new();
  let state = App{ _state: etherdream::State::default() };

  let ( fg, bg ) = scene::Builder::new()
    .add_scene( SceneId::List, Box::new( ViewScene{ _is_connected: false } ) )
    .set_default_scene( SceneId::List )
    .build( state ).unwrap();

  let thread = std::thread::spawn({
    let cancellation_token = cancellation_token.child_token();

    move ||{
      rt.block_on( async move {
        let mut tasks = task::JoinSet::<io::Result<()>>::new();

        // Start the scene background task
        tasks.spawn({
          let cancellation_token = cancellation_token.child_token();

          async move {
            tokio::select!{
              _ = cancellation_token.cancelled() => Ok( () ),
              _ = bg.run() => Ok( () )
            }
          }
        });

        let _ = tasks.join_all().await;
      })
    }
  });

  // [Blocks] Run the foreground ui. Blocks this thread until exited by user.
  fg.run();

  // Shutdown the tokio run-time
  cancellation_token.cancel();
  let _ = thread.join();






  let builder = simulator::Builder::default()
    .address( SocketAddr::new(
      IpAddr::V4( *matches.get_one::<Ipv4Addr>( "host" ).unwrap() ),
      *matches.get_one::<u16>( "port" ).unwrap() ) )
    .capacity( *matches.get_one::<u16>( "capacity" ).unwrap() )
    .verbose( *matches.get_one::<bool>( "verbose" ).unwrap() );

  match builder.start().await {
    Ok( simulator ) => {
      println!( "> Etherdream simulator address: {}", simulator.address() );
      println!( "> Use Ctrl+C to exit." );

      if signal::ctrl_c().await.is_err() {
        return Err( "Failed to setup ctrl+c handling, aborting...".to_owned() );
      }
    },
    Err( err ) => {
      return Err( format!( "Failed to start simulator: {}", err ) );
    }
  }

  Ok( () )
}

// - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - -  App

#[derive( Clone, Copy, Debug, Eq, Hash, PartialEq )]
enum SceneId { List }

struct App {
  _state: etherdream::State
}

impl scene::SceneController for App {
  type Action = ();
  type SceneId = SceneId;

  async fn invoke( &mut self, _action: Self::Action ) -> scene::SceneEvent<Self::SceneId> {
    scene::SceneEvent::None
  }

  async fn on_update( &mut self ) {
    //
  }
}

// - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - -  Scene

pub struct ViewScene {
  _is_connected: bool
}

impl scene::Scene<App> for ViewScene {
  fn on_enter( &mut self, _ctx: &scene::Context<App> ) { }

  fn on_key_down( &mut self, _key: KeyEvent, _ctx: &mut scene::Context<App> ) -> bool {
    true
  }

  fn on_update( &mut self, _ctx: &mut scene::Context<App> ) { }

  fn on_draw( &mut self, _area: Rect, _buf: &mut Buffer, _ctx: &scene::Context<App> ) { }
}