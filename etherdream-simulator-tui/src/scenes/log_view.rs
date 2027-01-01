use core::iter;

use ratatui::buffer::{ Buffer, CellWidth };
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::symbols::scrollbar::{ DOUBLE_VERTICAL, Set };
use ratatui::widgets::StatefulWidget;

static LOG_CAPACITY: usize = 512;

#[derive( Debug, Clone, Eq, PartialEq, Hash )]
pub struct Scrollbar<'a> {
  orientation: ScrollbarOrientation,
  thumb_style: Style,
  thumb_symbol: &'a str,
  track_style: Style,
  track_symbol: Option<&'a str>,
  begin_symbol: Option<&'a str>,
  begin_style: Style,
  end_symbol: Option<&'a str>,
  end_style: Style,
}

#[derive( Debug, Default, Clone, Eq, PartialEq, Hash )]
pub enum ScrollbarOrientation {
  /// Positions the scrollbar on the right, scrolling vertically
  #[default]
  VerticalRight
}

#[derive( Debug, Clone, Eq, PartialEq, Hash )]
pub struct ScrollbarState {
  /// The total length of the scrollable content.
  content_length: usize,
  ///
  logs: [String; LOG_CAPACITY],
  /// The current position within the scrollable content.
  position: usize,
  /// The length of content in current viewport.
  viewport_content_length: Option<usize>
}

#[derive( Debug, Default, Clone, Copy, Eq, PartialEq, Hash )]
pub enum ScrollDirection {
  /// Forward scroll direction, usually corresponds to scrolling downwards or rightwards.
  #[default]
  Forward,
  /// Backward scroll direction, usually corresponds to scrolling upwards or leftwards.
  Backward,
}

impl Default for Scrollbar<'_> {
  fn default() -> Self {
    Self::new( ScrollbarOrientation::default() )
  }
}

impl<'a> Scrollbar<'a> {
  #[must_use = "creates the Scrollbar"]
  pub const fn new( orientation: ScrollbarOrientation ) -> Self {
    Self::new_with_symbols( orientation, &DOUBLE_VERTICAL )
  }

  /// Creates a new scrollbar with the given orientation and symbol set.
  #[must_use = "creates the Scrollbar"]
  const fn new_with_symbols( orientation: ScrollbarOrientation, symbols: &Set<'a> ) -> Self {
    Self {
      orientation,
      thumb_symbol: symbols.thumb,
      thumb_style: Style::new(),
      track_symbol: Some(symbols.track),
      track_style: Style::new(),
      begin_symbol: Some(symbols.begin),
      begin_style: Style::new(),
      end_symbol: Some(symbols.end),
      end_style: Style::new(),
    }
  }

  #[must_use = "method moves the value of self and returns the modified value"]
  pub const fn orientation(mut self, orientation: ScrollbarOrientation) -> Self {
    self.orientation = orientation;
    self.symbols( DOUBLE_VERTICAL )
  }

  #[must_use = "method moves the value of self and returns the modified value"]
  pub const fn orientation_and_symbol(
    mut self,
    orientation: ScrollbarOrientation,
    symbols: Set<'a>,
  ) -> Self {
    self.orientation = orientation;
    self.symbols( symbols )
  }

  #[must_use = "method moves the value of self and returns the modified value"]
  pub const fn thumb_symbol( mut self, thumb_symbol: &'a str ) -> Self {
    self.thumb_symbol = thumb_symbol;
    self
  }

  #[must_use = "method moves the value of self and returns the modified value"]
  pub fn thumb_style<S: Into<Style>>( mut self, thumb_style: S ) -> Self {
    self.thumb_style = thumb_style.into();
    self
  }

  #[must_use = "method moves the value of self and returns the modified value"]
  pub const fn track_symbol( mut self, track_symbol: Option<&'a str> ) -> Self {
    self.track_symbol = track_symbol;
    self
  }

  #[must_use = "method moves the value of self and returns the modified value"]
  pub fn track_style<S: Into<Style>>( mut self, track_style: S ) -> Self {
    self.track_style = track_style.into();
    self
  }

  #[must_use = "method moves the value of self and returns the modified value"]
  pub const fn begin_symbol( mut self, begin_symbol: Option<&'a str> ) -> Self {
    self.begin_symbol = begin_symbol;
    self
  }

  #[must_use = "method moves the value of self and returns the modified value"]
  pub fn begin_style<S: Into<Style>>( mut self, begin_style: S ) -> Self {
    self.begin_style = begin_style.into();
    self
  }

  #[must_use = "method moves the value of self and returns the modified value"]
  pub const fn end_symbol( mut self, end_symbol: Option<&'a str> ) -> Self {
    self.end_symbol = end_symbol;
    self
  }

  #[must_use = "method moves the value of self and returns the modified value"]
  pub fn end_style<S: Into<Style>>( mut self, end_style: S ) -> Self {
    self.end_style = end_style.into();
    self
  }

  #[must_use = "method moves the value of self and returns the modified value"]
  pub const fn symbols( mut self, symbols: Set<'a> ) -> Self {
    self.thumb_symbol = symbols.thumb;
    if self.track_symbol.is_some() {
      self.track_symbol = Some(symbols.track);
    }
    if self.begin_symbol.is_some() {
      self.begin_symbol = Some(symbols.begin);
    }
    if self.end_symbol.is_some() {
      self.end_symbol = Some(symbols.end);
    }
    self
  }

  #[must_use = "method moves the value of self and returns the modified value"]
  pub fn style<S: Into<Style>>( mut self, style: S ) -> Self {
    let style = style.into();
    self.track_style = style;
    self.thumb_style = style;
    self.begin_style = style;
    self.end_style = style;
    self
  }
}

impl ScrollbarState {
  #[must_use = "creates the ScrollbarState"]
  pub const fn new( content_length: usize ) -> Self {
    Self {
      content_length,
      logs: [const{ String::new() }; LOG_CAPACITY],
      position: 0,
      viewport_content_length: None,
    }
  }

  #[must_use = "method moves the value of self and returns the modified value"]
  pub const fn position( mut self, position: usize ) -> Self {
    self.position = position;
    self
  }

  #[must_use = "method moves the value of self and returns the modified value"]
  pub const fn content_length( mut self, content_length: usize ) -> Self {
    self.content_length = content_length;
    self
  }

  #[must_use = "method moves the value of self and returns the modified value"]
  pub const fn viewport_content_length( mut self, viewport_content_length: usize ) -> Self {
    self.viewport_content_length = Some( viewport_content_length );
    self
  }

  pub const fn prev( &mut self ) {
    self.position = self.position.saturating_sub( 1 );
  }

  pub fn next( &mut self ) {
    self.position = self.position.saturating_add( 1 ).min( self.max_position() );
  }

  pub const fn first( &mut self ) {
    self.position = 0;
  }

  pub const fn last( &mut self ) {
    self.position = self.max_position();
  }

  pub fn scroll( &mut self, direction: ScrollDirection ) {
    match direction {
      ScrollDirection::Forward => self.next(),
      ScrollDirection::Backward => self.prev()
    }
  }

  #[must_use = "returns the current position within the scrollable content"]
  pub const fn get_position( &self ) -> usize {
    self.position
  }

  #[must_use]
  pub const fn get_content_length( &self ) -> usize {
    self.content_length
  }

  #[must_use]
  pub const fn get_viewport_content_length( &self ) -> Option<usize> {
    self.viewport_content_length
  }

  #[must_use = "returns whether the scroll position is at the start of the scrollable content"]
  pub const fn is_at_start( &self ) -> bool {
    self.position == 0
  }

  #[must_use = "returns whether the scroll position is at the end of the scrollable content"]
  pub const fn is_at_end( &self ) -> bool {
    self.position >= self.max_position()
  }

  const fn max_position( &self ) -> usize {
    let viewport_length =
      if let Some( length ) =self.viewport_content_length {
        length
      } else {
        1
      };

    self.content_length.saturating_sub( viewport_length )
  }
}

impl StatefulWidget for Scrollbar<'_> {
  type State = ScrollbarState;

  fn render( self, area: Rect, buf: &mut Buffer, state: &mut Self::State ) {
    let area = area.intersection( buf.area );

    if area.is_empty() {
      return;
    }

    if state.content_length == 0 || self.track_length_excluding_arrow_heads( area ) == 0 {
      return;
    }

    if let Some( area ) = self.scrollbar_area( area ) {
      let areas = area.columns().flat_map( Rect::rows );
      let bar_symbols = self.bar_symbols( area, state );

      for ( area, bar ) in areas.zip( bar_symbols ) {
        if let Some( ( symbol, style ) ) = bar {
          buf.set_string( area.x, area.y, symbol, style );
        }
      }
    }
  }
}

impl Scrollbar<'_> {
  fn bar_symbols(
    &self,
    area: Rect,
    state: &ScrollbarState,
  ) -> impl Iterator<Item = Option<(&str, Style)>> {
    let ( track_start_len, thumb_len, track_end_len ) = self.part_lengths(area, state);

    let begin = self.begin_symbol.map(|s| Some((s, self.begin_style)));
    let track = Some(self.track_symbol.map(|s| (s, self.track_style)));
    let thumb = Some(Some((self.thumb_symbol, self.thumb_style)));
    let end = self.end_symbol.map(|s| Some((s, self.end_style)));

    // `<`
    iter::once( begin )
      // `<═══`
      .chain( iter::repeat_n( track, track_start_len ) )
      // `<═══█████`
      .chain( iter::repeat_n( thumb, thumb_len ) )
      // `<═══█████═══════`
      .chain( iter::repeat_n( track, track_end_len ) )
      // `<═══█████═══════>`
      .chain( iter::once( end ) )
      .flatten()
  }

  /// Returns the lengths of the parts of a scrollbar
  ///
  /// The scrollbar has 3 parts of note:
  /// - `<═══█████═══════>`: full scrollbar
  /// - ` ═══             `: track start
  /// - `    █████        `: thumb
  /// - `         ═══════ `: track end
  ///
  /// This method returns the length of the start, thumb, and end as a tuple.
  fn part_lengths(&self, area: Rect, state: &ScrollbarState) -> (usize, usize, usize) {
    // This returns `value * scale / total`, rounded to the nearest integer, but rounding
    // up instead of rounding down (as is the case for plain integer division).
    //
    // The arithmetic is performed in `u128`: for extreme state values (for example a
    // `viewport_content_length` of `usize::MAX`) the intermediate product and the rounding
    // offset do not fit in a `usize`, which panicked in debug builds and rendered a too
    // short thumb in release builds.
    #[inline]
    const fn rounded_ratio(value: usize, scale: usize, total: u128) -> usize {
      let numerator = value as u128 * scale as u128;
      ((numerator + total / 2) / total) as usize
    }

    let track_length = self.track_length_excluding_arrow_heads(area) as usize;

    if track_length == 0 {
      return (0, 0, 0);
    }

    let viewport_length = self.viewport_length(state, area);

    let max_position = state.content_length.saturating_sub(1);
    let start_position = state.position.clamp(0, max_position);
    let max_viewport_position = max_position as u128 + viewport_length as u128;

    if max_viewport_position == 0 {
      // just in case to prevent division by zero
      return (0, track_length, 0);
    }

    let thumb_length = rounded_ratio(viewport_length, track_length, max_viewport_position)
      .clamp(1, track_length);

    let thumb_travel = track_length.saturating_sub(thumb_length);

    // The furthest an application can scroll to is `content_length - viewport_length`:
    // scrolling any further would push content out of the viewport. The thumb therefore has
    // to travel over that range, not over `content_length - 1 + viewport_length`, otherwise
    // it stops short of the end of the track once the content is fully scrolled. See
    // issue #1681.
    let max_scroll_position = state.content_length.saturating_sub(viewport_length);
    let thumb_start = if max_scroll_position == 0 {
      // The content fits inside the viewport, so there is nothing to scroll and the
      // position carries no information. Keep the historical rendering in that case so
      // that non-scrollable content is unaffected.
      rounded_ratio(start_position, track_length, max_viewport_position)
    } else {
      rounded_ratio(
        start_position.min(max_scroll_position),
        thumb_travel,
        max_scroll_position as u128,
      )
    }
      // Clamp so the thumb always fits within the track (`thumb_start + thumb_length <=
      // track_length`). Clamping to `track_length - 1` instead let a large thumb overrun the
      // track at the end, pushing the end symbol out of the rendered area. See issue #2582.
      .clamp(0, thumb_travel);

    let track_end = track_length.saturating_sub(thumb_start + thumb_length);
    (thumb_start, thumb_length, track_end)
  }

  fn scrollbar_area(&self, area: Rect) -> Option<Rect> {
    match self.orientation {
      ScrollbarOrientation::VerticalRight => area.columns().next_back(),
    }
  }

  /// Calculates length of the track excluding the arrow heads
  ///
  /// ```plain
  ///        ┌────────── track_length
  ///  vvvvvvvvvvvvvvv
  /// <═══█████═══════>
  /// ```
  fn track_length_excluding_arrow_heads(&self, area: Rect) -> u16 {
    let start_len = self.begin_symbol.map_or(0, CellWidth::cell_width);
    let end_len = self.end_symbol.map_or(0, CellWidth::cell_width);
    let arrows_len = start_len.saturating_add(end_len);

    area.height.saturating_sub(arrows_len)
  }

  const fn viewport_length(&self, state: &ScrollbarState, area: Rect) -> usize {
    if let Some( length ) = state.viewport_content_length {
      length
    } else {
      area.height as usize
    }
  }
}