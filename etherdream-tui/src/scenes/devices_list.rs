use std::fmt::Write;
use std::net::IpAddr;

use crossterm::event::{ KeyCode, KeyEvent };
use etherdream_util::scene;
use ratatui::buffer::Buffer;
use ratatui::layout::{ Constraint, Layout, Rect };
use ratatui::widgets::Widget;

use crate::app;
use super::common;

#[derive( Default )]
struct DeviceRow {
  ip: String,
  mac_addr: String
}

pub struct DevicesListScene {
  devices_title: String,
  table: common::InteractiveTable<3,IpAddr,DeviceRow>,
  version: usize
}

impl DevicesListScene {
  pub fn new() -> Self {
    let table = common::InteractiveTable::new(
      [ "IP", "MAC", "STATUS" ],
      [ Constraint::Length( 20 ), Constraint::Length( 35 ), Constraint::Fill( 1 ) ]
    );

    Self{
      devices_title: String::new(),
      table,
      version: 0
    }
  }
}

impl scene::Scene<app::State> for DevicesListScene {
  fn on_key_down( &mut self, key: KeyEvent, ctx: &mut scene::Context<app::State> ) -> bool {
    match key.code {
      KeyCode::Enter => {
        self.table.selected()
          .map(| ip | ctx.invoke( app::Action::SelectDevice( *ip ) ) )
          .unwrap_or( true )
      },
      key => self.table.handle_key_event( &key )
    }
  }

  fn on_update( &mut self, ctx: &mut scene::Context<app::State> ) {
    let state = ctx.read_state();

    if state.devices_version() != self.version {
      self.table.clear();

      for ( ip, device ) in state.devices() {
        self.table.insert( *ip, DeviceRow{ ip: ip.to_string(), mac_addr: device.mac_address().to_string() } );
      }

      self.version = state.devices_version();
      let _ = write!( &mut self.devices_title, " Etherdream Devices [{}] ", self.table.len() );
    }
  }

  fn on_draw( &mut self, area: Rect, buf: &mut Buffer, ctx: &scene::Context<app::State> ) {
    let layout = Layout::vertical([ Constraint::Fill( 1 ), Constraint::Length( 1 ) ]);
    let [ body_area, footer_area ] = area.layout( &layout );

    let block = common::make_block( Some( &self.devices_title ) );
    let inner_area = block.inner( body_area );

    if self.table.is_empty() {
      Widget::render( block, body_area, buf );
      common::draw_centered_line( "Listening for devices...", common::INFO_TEXT_STYLE.italic(), inner_area, buf );
      common::draw_footer( "Use 'q' to quit.", footer_area, buf );
    } else {
      let state = ctx.read_state();

      Widget::render( block, body_area, buf );

      self.table.render( inner_area, buf, |( k, v ), _ |{
        let status = match state.sequencer( k ) {
          Some( sequencer ) => if sequencer.is_playing() { "PLAYING" } else { "CONNECTED" },
          None => "DISCONNECTED"
        };

        [ v.ip.as_str(), v.mac_addr.as_str(), status ]
      });

      common::draw_footer( "Use ↓↑ to move, '<Enter>' to select a device, 'q' to quit.", footer_area, buf );
    }
  }
}