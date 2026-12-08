//! Simulator command-line application.
use std::env;
use std::fmt::Write;
use std::io;
use std::net::{ IpAddr, Ipv4Addr, SocketAddr };
use std::sync::{ Arc, RwLock };

use clap::{ Arg, Command };
use crossterm::event::KeyEvent;
use etherdream::protocol;
use etherdream_simulator as simulator;
use etherdream_util::scene;
use ratatui::buffer::Buffer;
use ratatui::layout::{ Constraint, Layout, Rect };
use ratatui::style::{ Color, Style };
use ratatui::text::Line;
use ratatui::widgets::{ Block, Padding, Row, Table, Widget };
use tokio::task;
use tokio_util::sync::CancellationToken;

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
  let builder = simulator::Builder::default()
    .address( SocketAddr::new(
      IpAddr::V4( *matches.get_one::<Ipv4Addr>( "host" ).unwrap() ),
      *matches.get_one::<u16>( "port" ).unwrap() ) )
    .capacity( *matches.get_one::<u16>( "capacity" ).unwrap() )
    .state( state );

  let ( fg, bg ) = scene::Builder::new()
    .add_scene( SceneId::List, Box::new( ViewScene::new( &builder.intrinsics() ) ) )
    .set_default_scene( SceneId::List )
    .build( app ).unwrap();

  let thread = std::thread::spawn({
    let cancellation_token = cancellation_token.child_token();

    move ||{
      rt.block_on( async move {
        let mut tasks = task::JoinSet::<io::Result<()>>::new();

        tasks.spawn( async move {
          let _ = builder.start().await;
          println!("testing testing testing...");
          Ok( () )
        });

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

#[derive( Clone, Copy, Debug, Eq, Hash, PartialEq )]
enum SceneId { List }

struct App {
  state: Arc<RwLock<protocol::State>>
}

impl scene::SceneController for App {
  type Action = ();
  type SceneId = SceneId;

  async fn invoke( &mut self, _action: Self::Action ) -> scene::SceneEvent<Self::SceneId> {
    scene::SceneEvent::None
  }
}

// ================================================= Terminal Interface: Scenes

pub static HIGHLIGHT_COLOR: Color = Color::Rgb( 183, 116, 249 );
pub static HIGHLIGHT_BORDER_STYLE: Style = Style::new().fg( HIGHLIGHT_COLOR );
pub static HIGHLIGHT_TEXT_STYLE: Style = Style::new().bold().fg( HIGHLIGHT_COLOR );

pub struct ViewScene {
  light_engine_state: String,
  mac_addr: String,
  max_points_per_second: String,
  playback_flags: String,
  playback_state: String,
  point_buffer_capacity: String,
  point_buffer_count: String,
  points_per_second: String,
  source: String,
  version: String
}

impl ViewScene {
  fn new( properties: &protocol::Intrinsics ) -> Self {
    Self{
      light_engine_state: protocol::LightEngineState::default().to_string(),
      mac_addr: properties.mac_address.to_string(),
      max_points_per_second: properties.max_points_per_second.to_string(),
      playback_flags: String::from( "-" ),
      playback_state: protocol::PlaybackState::default().to_string(),
      point_buffer_capacity: properties.buffer_capacity.to_string(),
      point_buffer_count: String::from( "0" ),
      points_per_second: String::from( "-" ),
      source: protocol::Source::default().to_string(),
      version: format!( "software={} hardware={}", properties.version.hardware, properties.version.software )
    }
  }
}

impl scene::Scene<App> for ViewScene {
  fn on_enter( &mut self, _ctx: &scene::Context<App> ) { }

  fn on_key_down( &mut self, _key: KeyEvent, _ctx: &mut scene::Context<App> ) -> bool {
    false
  }

  fn on_update( &mut self, ctx: &mut scene::Context<App> ) {
    let ctx = ctx.read_state();

    if let Ok( state ) = ctx.state.read() {
      self.light_engine_state.clear();
      let _ = write!( &mut self.light_engine_state, "{}", state.light_engine_state );

      self.playback_flags.clear();
      let _ = write!(
        &mut self.playback_flags,
        "E-stop={}; Shutter={}; Underflow={}",
        state.is_e_stop(), state.is_shutter_open(), state.is_underflow() );

      self.playback_state.clear();
      let _ = write!( &mut self.playback_state, "{}", state.playback_state );

      self.point_buffer_count.clear();
      let _ = write!( &mut self.point_buffer_count, "{}", state.points_buffered );

      self.points_per_second.clear();
      let _ = write!( &mut self.points_per_second, "{}", state.points_per_second );

      self.source.clear();
      let _ = write!( &mut self.source, "{}", state.source );
    }
  }

  fn on_draw( &mut self, area: Rect, buf: &mut Buffer, _ctx: &scene::Context<App> ) {
    let block = Block::bordered()
      .border_style( HIGHLIGHT_BORDER_STYLE )
      .padding( Padding::new( 1, 1, 0, 0 ) )
      .title( Line::raw( "SIMULATOR" ).centered().style( HIGHLIGHT_TEXT_STYLE ) );

    let [ intrinsics_area, state_area ] = block.inner( area )
      .layout( &Layout::vertical([ Constraint::Length( 8 ), Constraint::Fill( 1 ) ]) );

    // Render intrinsics
    let intrinsics_block = Block::new()
      .style( HIGHLIGHT_BORDER_STYLE )
      .title( Line::styled( "INTRINSICS:", HIGHLIGHT_TEXT_STYLE ) );

    let intrinsic_rows = [
      Row::new([ "IP address:", "" ]),
      Row::new([ "MAC address:", &self.mac_addr ]),
      Row::new([ "Point buffer capacity:", &self.point_buffer_capacity ]),
      Row::new([ "Max points per second:", &self.max_points_per_second ]),
      Row::new([ "Version:", &self.version ]),
    ];

    let intrinsics_table = Table::new( intrinsic_rows, [ Constraint::Length( 23 ), Constraint::Fill( 1 ) ])
      .block( intrinsics_block );

    // Render state
    let state_block = Block::new()
      .style( HIGHLIGHT_BORDER_STYLE )
      .title( Line::styled( "STATE:", HIGHLIGHT_TEXT_STYLE ) );

    let mut rows = Vec::with_capacity( 50 );
    rows.push( Row::new([ "Light Engine State:", &self.light_engine_state ]) );
    rows.push( Row::new([ "Playback Flags:", &self.playback_flags ]) );
    rows.push( Row::new([ "Playback State:", &self.playback_state ]) );
    rows.push( Row::new([ "Point Buffer Count:", &self.point_buffer_count ]) );
    rows.push( Row::new([ "Points Per Second:", &self.points_per_second ]) );
    rows.push( Row::new([ "Source:", &self.source ]) );

    let state_table = Table::new( rows, [ Constraint::Length( 23 ), Constraint::Fill( 1 ) ])
      .block( state_block );

    Widget::render( block, area, buf );
    Widget::render( intrinsics_table, intrinsics_area, buf );
    Widget::render( state_table, state_area, buf );
  }
}