use crossterm::event::{ KeyCode, KeyEvent };
use etherdream_util::scene;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use crate::{ Actions, App };

pub struct LogScene {

}

impl LogScene {
  pub fn new() -> Self {
    Self{}
  }
}

impl scene::Scene<App> for LogScene {
  fn on_key_down( &mut self, key: KeyEvent, ctx: &mut scene::Context<App> ) -> bool {
    match key.code {
      KeyCode::Char( 's' ) => ctx.invoke( Actions::ViewSimulator ),
      _ => false
    }
  }

  fn on_draw( &mut self, _area: Rect, _buf: &mut Buffer, _ctx: &scene::Context<App> ) {

  }
}