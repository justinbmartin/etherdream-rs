use std::fmt::Write;

use crossterm::event::{ KeyCode, KeyEvent };
use etherdream::protocol;
use etherdream_util::scene;
use ratatui::buffer::Buffer;
use ratatui::layout::{ Constraint, Layout, Rect };
use ratatui::style::{ Color, Style };
use ratatui::text::Line;
use ratatui::widgets::{ Block, Padding, Paragraph, Row, Table, Widget };

use crate::{ Actions, App };

pub static HIGHLIGHT_COLOR: Color = Color::Rgb( 183, 116, 249 );
pub static HIGHLIGHT_BORDER_STYLE: Style = Style::new().fg( HIGHLIGHT_COLOR );
pub static HIGHLIGHT_TEXT_STYLE: Style = Style::new().bold().fg( HIGHLIGHT_COLOR );
pub static INFO_TEXT_STYLE: Style = Style::new().fg( Color::Rgb( 150, 150, 150 ) );

pub struct SimulatorScene {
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

impl SimulatorScene {
  pub fn new( properties: &protocol::Intrinsics ) -> Self {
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

impl scene::Scene<App> for SimulatorScene {
  fn on_key_down( &mut self, key: KeyEvent, ctx: &mut scene::Context<App> ) -> bool {
    match key.code {
      KeyCode::Char( 'l' ) => ctx.invoke( Actions::ViewLogs ),
      _ => false
    }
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
    let layout = Layout::vertical([ Constraint::Fill( 1 ), Constraint::Length( 1 ) ]);
    let [ body_area, footer_area ] = area.layout( &layout );

    let block = Block::bordered()
      .border_style( HIGHLIGHT_BORDER_STYLE )
      .padding( Padding::new( 1, 1, 0, 0 ) )
      .title( Line::raw( "SIMULATOR" ).centered().style( HIGHLIGHT_TEXT_STYLE ) );

    let [ intrinsics_area, state_area ] = block.inner( body_area )
      .layout( &Layout::vertical([ Constraint::Length( 8 ), Constraint::Fill( 1 ) ]) );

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

    let footer = Paragraph::new( " <s>tate, <l>og " ).style( INFO_TEXT_STYLE ).centered();

    Widget::render( block, body_area, buf );
    Widget::render( intrinsics_table, intrinsics_area, buf );
    Widget::render( state_table, state_area, buf );
    Widget::render( footer, footer_area, buf );
  }
}