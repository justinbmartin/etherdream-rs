use ratatui::style::{ Color, Style };

pub static HIGHLIGHT_COLOR: Color = Color::Rgb( 183, 116, 249 );
pub static HIGHLIGHT_BORDER_STYLE: Style = Style::new().fg( HIGHLIGHT_COLOR );
pub static HIGHLIGHT_TEXT_STYLE: Style = Style::new().bold().fg( HIGHLIGHT_COLOR );
pub static INFO_TEXT_STYLE: Style = Style::new().fg( Color::Rgb( 150, 150, 150 ) );