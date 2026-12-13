//! Simulator command-line application.
mod scenes;

use std::env;
use std::io;
use std::net::{ IpAddr, Ipv4Addr, SocketAddr };
use std::sync::{ Arc, RwLock };

use clap::{ Arg, Command };
use etherdream::protocol;
use etherdream_simulator as simulator;
use etherdream_util::scene;
use tokio::sync::mpsc;
use tokio::task;
use tokio_util::sync::CancellationToken;

#[derive( Debug )]
pub enum Actions { ViewLogs, ViewSimulator }

#[derive( Clone, Copy, Debug, Eq, Hash, PartialEq )]
pub enum SceneId { Logs, Simulator }

fn main() -> Result<(),String> {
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
  let state = Arc::new( RwLock::new( protocol::State::default() ) );
  let app = App{ state: state.clone() };

  //
  let ( logger_tx, mut logger_rx ) = mpsc::channel( 1000 );

  let builder = simulator::Builder::default()
    .address( SocketAddr::new(
      IpAddr::V4( *matches.get_one::<Ipv4Addr>( "host" ).unwrap() ),
      *matches.get_one::<u16>( "port" ).unwrap() ) )
    .capacity( *matches.get_one::<u16>( "capacity" ).unwrap() )
    .logger( logger_tx )
    .state( state );

  let ( fg, bg ) = scene::Builder::new()
    .add_scene( SceneId::Logs, Box::new( scenes::LogScene::new() ) )
    .add_scene( SceneId::Simulator, Box::new( scenes::SimulatorScene::new( &builder.intrinsics() ) ) )
    .set_default_scene( SceneId::Simulator )
    .build( app ).unwrap();

  let thread = std::thread::spawn({
    let cancellation_token = cancellation_token.child_token();

    move ||{
      rt.block_on( async move {
        let mut tasks = task::JoinSet::<io::Result<()>>::new();

        tasks.spawn({
          let cancellation_token = cancellation_token.child_token();

          async move {
            tokio::select!{
              _ = cancellation_token.cancelled() => Ok( () ),
              _ = async move {
                let _ = builder.start().await;
                while let Some( _log_msg ) = logger_rx.recv().await { }
              } => Ok( () )
            }
        }});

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

  Ok( () )
}

// ======================================================================== App

pub struct App {
  state: Arc<RwLock<protocol::State>>
}

impl scene::SceneController for App {
  type Action = Actions;
  type SceneId = SceneId;

  async fn invoke( &mut self, action: Self::Action ) -> scene::SceneEvent<Self::SceneId> {
    match action {
      Actions::ViewLogs => scene::SceneEvent::Switch( SceneId::Logs ),
      Actions::ViewSimulator => scene::SceneEvent::Switch( SceneId::Simulator )
    }
  }
}