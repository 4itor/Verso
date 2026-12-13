//! SVG icons, rendered with resvg at whatever size is needed so they stay
//! crisp at 300 dpi. Icons are drawn as a coverage mask, so they can be any gray.

use std::collections::HashMap;

use resvg::{tiny_skia, usvg};

use super::Canvas;
use crate::geom::Rect;

/// The Lucide icons in `assets/icons/`.
#[allow(dead_code)] // some are for screens still to come (library, settings)
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    ArrowLeft,
    ChevronLeft,
    ChevronRight,
    ChevronDown,
    ChevronUp,
    List,
    TextSize,
    Settings,
    Sun,
    Moon,
    Close,
    Check,
    BookOpen,
    Info,
    Menu,
    Exit,
    Folder,
    FolderPlus,
    Pencil,
    SquareCheck,
    FolderInput,
    ClipboardPaste,
    Search,
    Trash,
    Battery,
    BatteryCharging,
    Globe,
    Wifi,
    Bluetooth,
    Transfer,
    Home,
    Refresh,
    Flame,
    Terminal,
    Portrait,
    Landscape,
    Expand,
    Collapse,
    Highlighter,
    /// The highlight styles (Lucide `underline` and `strikethrough`); a
    /// fill is `Highlighter`.
    Underline,
    Strikethrough,
    Extend,
    Bookmark,
    BookmarkFilled,
    /// The library sort button (Lucide `arrow-down-up`).
    Sort,
    /// The mark on a bookmarked page: a filled ribbon about 3.4 × 5.5 mm,
    /// flat at the top so it hangs from the screen edge.
    BookmarkRibbon,
    /// The Top Drawer's Sleep tile.
    Power,
    /// The Top Drawer's Report tile (Lucide `triangle-alert`).
    Report,
    /// Home's Reading stats card (Lucide `bar-chart-2`).
    BarChart,
    /// The image viewer's zoom steps (Lucide `minus` and `plus`).
    ZoomOut,
    ZoomIn,
    /// The image viewer's quarter turn (Lucide `rotate-cw-square`).
    Rotate,
    /// The image viewer's blank-margin trim (Lucide `crop`).
    Crop,
    /// Page layout: a page with top and bottom bars.
    Layout,
    /// Pin / unpin a book in Home's Recent books row (Lucide `pin` / `pin-off`).
    Pin,
    PinOff,
    /// The Top Drawer's Sync tile (Lucide `refresh-cw`).
    Sync,
    /// The Top Drawer's Screenshot tile (Lucide `camera`).
    Camera,
    /// The top bar's Catalogs button (Lucide `library`).
    Library,
}

impl Icon {
    #[cfg(test)]
    pub const ALL: [Icon; 59] = [
        Icon::ArrowLeft,
        Icon::ChevronLeft,
        Icon::ChevronRight,
        Icon::ChevronDown,
        Icon::ChevronUp,
        Icon::List,
        Icon::TextSize,
        Icon::Settings,
        Icon::Sun,
        Icon::Moon,
        Icon::Close,
        Icon::Check,
        Icon::BookOpen,
        Icon::Info,
        Icon::Menu,
        Icon::Exit,
        Icon::Folder,
        Icon::FolderPlus,
        Icon::Pencil,
        Icon::SquareCheck,
        Icon::FolderInput,
        Icon::ClipboardPaste,
        Icon::Search,
        Icon::Trash,
        Icon::Battery,
        Icon::BatteryCharging,
        Icon::Globe,
        Icon::Wifi,
        Icon::Bluetooth,
        Icon::Transfer,
        Icon::Home,
        Icon::Refresh,
        Icon::Flame,
        Icon::Terminal,
        Icon::Portrait,
        Icon::Landscape,
        Icon::Expand,
        Icon::Collapse,
        Icon::Highlighter,
        Icon::Underline,
        Icon::Strikethrough,
        Icon::Extend,
        Icon::Bookmark,
        Icon::BookmarkFilled,
        Icon::BookmarkRibbon,
        Icon::Sort,
        Icon::Power,
        Icon::Report,
        Icon::BarChart,
        Icon::ZoomOut,
        Icon::ZoomIn,
        Icon::Rotate,
        Icon::Crop,
        Icon::Layout,
        Icon::Pin,
        Icon::PinOff,
        Icon::Sync,
        Icon::Camera,
        Icon::Library,
    ];

    fn svg(self) -> &'static str {
        match self {
            Icon::ArrowLeft => include_str!("../../../../assets/icons/arrow-left.svg"),
            Icon::ChevronLeft => include_str!("../../../../assets/icons/chevron-left.svg"),
            Icon::ChevronRight => include_str!("../../../../assets/icons/chevron-right.svg"),
            Icon::ChevronDown => include_str!("../../../../assets/icons/chevron-down.svg"),
            Icon::ChevronUp => include_str!("../../../../assets/icons/chevron-up.svg"),
            Icon::List => include_str!("../../../../assets/icons/list.svg"),
            Icon::TextSize => include_str!("../../../../assets/icons/a-large-small.svg"),
            Icon::Settings => include_str!("../../../../assets/icons/settings.svg"),
            Icon::Sun => include_str!("../../../../assets/icons/sun.svg"),
            Icon::Moon => include_str!("../../../../assets/icons/moon.svg"),
            Icon::Close => include_str!("../../../../assets/icons/x.svg"),
            Icon::Check => include_str!("../../../../assets/icons/check.svg"),
            Icon::BookOpen => include_str!("../../../../assets/icons/book-open.svg"),
            Icon::Info => include_str!("../../../../assets/icons/info.svg"),
            Icon::Menu => include_str!("../../../../assets/icons/menu.svg"),
            Icon::Exit => include_str!("../../../../assets/icons/log-out.svg"),
            Icon::Search => include_str!("../../../../assets/icons/search.svg"),
            Icon::Folder => include_str!("../../../../assets/icons/folder.svg"),
            Icon::FolderPlus => include_str!("../../../../assets/icons/folder-plus.svg"),
            Icon::SquareCheck => include_str!("../../../../assets/icons/square-check.svg"),
            Icon::FolderInput => include_str!("../../../../assets/icons/folder-input.svg"),
            Icon::ClipboardPaste => include_str!("../../../../assets/icons/clipboard-paste.svg"),
            Icon::Pencil => include_str!("../../../../assets/icons/pencil.svg"),
            Icon::Trash => include_str!("../../../../assets/icons/trash-2.svg"),
            Icon::Battery => include_str!("../../../../assets/icons/battery.svg"),
            Icon::BatteryCharging => include_str!("../../../../assets/icons/battery-charging.svg"),
            Icon::Globe => include_str!("../../../../assets/icons/globe.svg"),
            Icon::Wifi => include_str!("../../../../assets/icons/wifi.svg"),
            Icon::Bluetooth => include_str!("../../../../assets/icons/bluetooth.svg"),
            Icon::Transfer => include_str!("../../../../assets/icons/arrow-left-right.svg"),
            Icon::Home => include_str!("../../../../assets/icons/house.svg"),
            Icon::Refresh => include_str!("../../../../assets/icons/rotate-cw.svg"),
            Icon::Flame => include_str!("../../../../assets/icons/flame.svg"),
            Icon::Terminal => include_str!("../../../../assets/icons/terminal.svg"),
            Icon::Portrait => include_str!("../../../../assets/icons/portrait.svg"),
            Icon::Landscape => include_str!("../../../../assets/icons/landscape.svg"),
            Icon::Expand => include_str!("../../../../assets/icons/maximize-2.svg"),
            Icon::Collapse => include_str!("../../../../assets/icons/minimize-2.svg"),
            Icon::Highlighter => include_str!("../../../../assets/icons/highlighter.svg"),
            Icon::Underline => include_str!("../../../../assets/icons/underline.svg"),
            Icon::Strikethrough => include_str!("../../../../assets/icons/strikethrough.svg"),
            Icon::Extend => include_str!("../../../../assets/icons/move-horizontal.svg"),
            Icon::Bookmark => include_str!("../../../../assets/icons/bookmark.svg"),
            Icon::BookmarkFilled => include_str!("../../../../assets/icons/bookmark-filled.svg"),
            Icon::BookmarkRibbon => include_str!("../../../../assets/icons/bookmark-ribbon.svg"),
            Icon::Sort => include_str!("../../../../assets/icons/arrow-down-up.svg"),
            Icon::Power => include_str!("../../../../assets/icons/power.svg"),
            Icon::Report => include_str!("../../../../assets/icons/triangle-alert.svg"),
            Icon::BarChart => include_str!("../../../../assets/icons/bar-chart-2.svg"),
            Icon::ZoomOut => include_str!("../../../../assets/icons/minus.svg"),
            Icon::ZoomIn => include_str!("../../../../assets/icons/plus.svg"),
            Icon::Rotate => include_str!("../../../../assets/icons/rotate-cw-square.svg"),
            Icon::Crop => include_str!("../../../../assets/icons/crop.svg"),
            Icon::Layout => include_str!("../../../../assets/icons/layout.svg"),
            Icon::Pin => include_str!("../../../../assets/icons/pin.svg"),
            Icon::PinOff => include_str!("../../../../assets/icons/pin-off.svg"),
            Icon::Sync => include_str!("../../../../assets/icons/refresh-cw.svg"),
            Icon::Camera => include_str!("../../../../assets/icons/camera.svg"),
            Icon::Library => include_str!("../../../../assets/icons/library.svg"),
        }
    }
}

#[derive(Default)]
pub struct IconRenderer {
    /// Rendered masks by icon and size, so redraws are just a blit.
    masks: HashMap<(Icon, u32, u32), Vec<u8>>,
}

impl IconRenderer {
    /// Draws `icon` scaled to fit `rect`, centred.
    pub fn draw(&mut self, canvas: &mut Canvas, icon: Icon, rect: Rect, gray: u8) {
        if rect.is_empty() {
            return;
        }
        let (w, h) = (rect.w as u32, rect.h as u32);
        let mask = self.masks.entry((icon, w, h)).or_insert_with(|| render_mask(icon, w, h));
        canvas.blend_mask(rect.x, rect.y, w, h, mask, gray, rect);
    }
}

fn render_mask(icon: Icon, w: u32, h: u32) -> Vec<u8> {
    let tree = usvg::Tree::from_str(icon.svg(), &usvg::Options::default()).expect("bundled icon is valid SVG");
    let size = tree.size();
    let scale = (w as f32 / size.width()).min(h as f32 / size.height());
    let dx = (w as f32 - size.width() * scale) / 2.0;
    let dy = (h as f32 - size.height() * scale) / 2.0;
    let mut pixmap = tiny_skia::Pixmap::new(w, h).expect("icon size is non-zero");
    let transform = tiny_skia::Transform::from_translate(dx, dy).pre_scale(scale, scale);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    pixmap.pixels().iter().map(|p| p.alpha()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_render() {
        for icon in Icon::ALL {
            let mask = render_mask(icon, 48, 48);
            assert!(mask.iter().any(|&a| a > 200), "{icon:?} is blank");
        }
    }
}
