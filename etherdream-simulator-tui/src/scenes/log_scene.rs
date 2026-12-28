use std::fmt::Write;
use std::time::Instant;

use crossterm::event::{ KeyCode, KeyEvent };
use etherdream::protocol::Command;
use etherdream_simulator::Direction;
use etherdream_util::scene;
use ratatui::buffer::Buffer;
use ratatui::layout::{ Constraint, Layout, Rect };
use ratatui::text::{ Line, Text };
use ratatui::widgets::{ Block, Padding, Paragraph, Scrollbar, ScrollbarOrientation, ScrollbarState, StatefulWidget, Widget };
use tokio::sync::broadcast;

use crate::{ Actions, App };
use super::common;

static LOG_CAPACITY: usize = 512;

pub struct LogScene {
  logger_rx: broadcast::Receiver<( Instant, Direction, Command )>,
  logs: [String; LOG_CAPACITY],
  log_index: usize,
  log_size: usize,
  scroll: usize,
  scroll_state: ScrollbarState
}

impl LogScene {
  pub fn new( logger_rx: broadcast::Receiver<( Instant, Direction, Command )> ) -> Self {
    Self{
      logger_rx,
      logs: [const{ String::new() }; LOG_CAPACITY],
      log_index: 0,
      log_size: 0,
      scroll: 0,
      scroll_state: ScrollbarState::default()
    }
  }
}

impl scene::Scene<App> for LogScene {
  fn on_key_down( &mut self, key: KeyEvent, ctx: &mut scene::Context<App> ) -> bool {
    match key.code {
      KeyCode::Char( 'j' ) | KeyCode::Down => {
        self.scroll = self.scroll.saturating_add( 1 );
        self.scroll_state = self.scroll_state.position( self.scroll );
        true
      }
      KeyCode::Char( 'k' ) | KeyCode::Up => {
        self.scroll = self.scroll.saturating_sub( 1 );
        self.scroll_state = self.scroll_state.position( self.scroll );
        true
      }
      KeyCode::Char( 's' ) => ctx.invoke( Actions::ViewSimulator ),
      _ => false
    }
  }

  fn on_update( &mut self, _ctx: &mut scene::Context<App> ) {
    loop {
      match self.logger_rx.try_recv() {
        Ok( ( _instant, dir, msg ) ) => {
          let dir_txt = if matches!( dir, Direction::In ) { ">" } else { "<" };
          self.logs[self.log_index].clear();
          let _ = write!( self.logs[self.log_index], "{} {} {}", dir_txt, self.log_index, msg );
          self.log_index = ( self.log_index + 1 ) % LOG_CAPACITY;
          self.log_size = ( self.log_size + 1 ).min( LOG_CAPACITY );
        }
        Err( broadcast::error::TryRecvError::Lagged( n ) ) => {
          let _ = write!( self.logs[self.log_index], "(Missed {} messages...)", n );
          self.log_index = ( self.log_index + 1 ) % LOG_CAPACITY;
          self.log_size = ( self.log_size + 1 ).min( LOG_CAPACITY );
        }
        Err( _ ) => break
      }
    }
  }

  fn on_draw( &mut self, area: Rect, buf: &mut Buffer, _ctx: &scene::Context<App> ) {
    let layout = Layout::vertical([ Constraint::Fill( 1 ), Constraint::Length( 1 ) ]);
    let [ body_area, footer_area ] = area.layout( &layout );

    let block = Block::bordered()
      .border_style( common::HIGHLIGHT_BORDER_STYLE )
      .padding( Padding::new( 1, 1, 0, 0 ) )
      .title( Line::raw( "LOGS" ).centered().style( common::HIGHLIGHT_TEXT_STYLE ) );

    let text = to_lines( &self.logs, LOG_CAPACITY, self.log_index, self.log_size );
    let paragraph = Paragraph::new( text )
      .block( block )
      .scroll( ( self.scroll as u16, 0 ) );

    let scrollbar = Scrollbar::new( ScrollbarOrientation::VerticalRight )
      .begin_symbol( Some( "↑" ) )
      .end_symbol( Some( "↓" ) );

    let footer = Paragraph::new( "Use 's' for simulator, 'l' for logs" ).style( common::INFO_TEXT_STYLE ).centered();

    Widget::render( paragraph, body_area, buf );
    StatefulWidget::render( scrollbar, body_area, buf, &mut self.scroll_state );
    Widget::render( footer, footer_area, buf );
  }
}

fn to_lines( strings: &'_ [String; LOG_CAPACITY], capacity: usize, index: usize, size: usize ) -> Text<'_> {
  strings.iter().map(|s| Line::from( s.as_str() )).collect()
}