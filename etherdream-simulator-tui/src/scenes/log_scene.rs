use std::fmt::Write;

use crossterm::event::{ KeyCode, KeyEvent };
use etherdream::protocol::Command;
use etherdream_simulator::Direction;
use etherdream_util::scene;
use ratatui::buffer::Buffer;
use ratatui::layout::{ Constraint, Layout, Rect };
use ratatui::text::{ Line, Text };
use ratatui::widgets::{ Block, Padding, Paragraph, StatefulWidget, Widget };
use tokio::sync::broadcast;
use etherdream_util::scene::Context;

use crate::{ Actions, App };
use super::{ common, log_view };

static LOG_CAPACITY: usize = 512;

pub struct LogScene {
  logger_rx: broadcast::Receiver<( String, Direction, Command )>,
  logs: [String; LOG_CAPACITY],
  log_index: usize, // where the next log will be written to
  log_size: usize, // the number of log msgs populated in buffer
  scroll_pos: usize,
  scroll_state: log_view::ScrollbarState,
  scroll_viewport_area: Rect
}

impl LogScene {
  pub fn new( logger_rx: broadcast::Receiver<( String, Direction, Command )> ) -> Self {
    Self{
      logger_rx,
      logs: [const{ String::new() }; LOG_CAPACITY],
      log_index: 0,
      log_size: 0,
      scroll_pos: 0,
      scroll_state: log_view::ScrollbarState::new( 0 ),
      scroll_viewport_area: Rect::default()
    }
  }
}

impl scene::Scene<App> for LogScene {
  fn on_enter( &mut self, _ctx: &Context<App> ) {
    for ( i, log ) in self.logs.iter_mut().enumerate() {
      log.clear();
      let _ = write!( log, "#{} message...", i );
    }

    self.log_index = 0;
    self.log_size = 29; // this is one more than debug viewport
  }

  fn on_key_down( &mut self, key: KeyEvent, ctx: &mut Context<App> ) -> bool {
    match key.code {
      KeyCode::Char( 'j' ) | KeyCode::Down => {
        //let scroll_pos = self.scroll_state.get_position().saturating_add( 1 );
        self.log_index = self.log_index.saturating_add( 1 );
        self.scroll_state.next();
        true
      }
      KeyCode::Char( 'k' ) | KeyCode::Up => {
        //let scroll_pos = self.scroll_state.get_position().saturating_sub( 1 );
        self.log_index = self.log_index.saturating_sub( 1 );
        self.scroll_state.prev();
        true
      }
      KeyCode::Char( 's' ) => ctx.invoke( Actions::ViewSimulator ),
      _ => false
    }
  }

  fn on_update( &mut self, _ctx: &mut Context<App> ) {
    loop {
      match self.logger_rx.try_recv() {
        Ok( ( time, dir, msg ) ) => {
          let dir_txt = if matches!( dir, Direction::In ) { ">" } else { "<" };
          self.logs[self.log_index].clear();
          let _ = write!( self.logs[self.log_index], "{} {} {} {}", time, dir_txt, self.log_index, msg );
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

    //
    self.scroll_viewport_area = block.inner( body_area );

    let scrollable =
      if self.log_size > usize::from( self.scroll_viewport_area.height ) {
        ( self.log_size + 1 ) - usize::from( self.scroll_viewport_area.height )
      } else {
        1
      };

    self.scroll_state = log_view::ScrollbarState::new( scrollable )
      .position( self.scroll_state.get_position() );

    let text = to_lines( &self.logs, self.scroll_viewport_area, LOG_CAPACITY, self.log_index, self.log_size );
    let paragraph = Paragraph::new( text )
      .block( block )
      .scroll( ( self.scroll_state.get_position() as u16, 0 ) );

    let scrollbar = log_view::Scrollbar::new( log_view::ScrollbarOrientation::VerticalRight )
      .begin_symbol( Some( "↑" ) )
      .end_symbol( Some( "↓" ) );

    let footer = Paragraph::new( "Use 's' for simulator, 'l' for logs" ).style( common::INFO_TEXT_STYLE ).centered();

    Widget::render( paragraph, body_area, buf );
    StatefulWidget::render( scrollbar, body_area, buf, &mut self.scroll_state );
    Widget::render( footer, footer_area, buf );
  }
}

fn to_lines( messages: &'_ [String; LOG_CAPACITY], area: Rect, _capacity: usize, index: usize, size: usize ) -> Text<'_> {
  let mut text = Text::<'_>::default();

  let max = size.min( usize::from( area.height ) );

  for msg in &messages[index..max] {
    text.push_line( Line::from( msg.as_str() ) );
  }

  text
}