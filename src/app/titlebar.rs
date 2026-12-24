//! La fenêtre sous Linux : réduire, agrandir et fermer à la manière de
//! Windows, au bout de la barre du haut (`navbar`). Sous Wayland, GNOME ne
//! dessine pas la barre des applications comme la nôtre ; la nôtre est la même
//! partout. Sans les décorations du système, déplacer et redimensionner nous
//! reviennent aussi. Le Mac garde ses propres boutons.
use super::*;
use egui::viewport::ResizeDirection;
use egui::{CursorIcon, ViewportCommand};

const BUTTON: f32 = 46.0;
/// Largeur du bord de la fenêtre qui sert à la redimensionner.
const EDGE: f32 = 5.0;
const CLOSE: Color32 = Color32::from_rgb(196, 43, 28);

#[derive(Clone, Copy, PartialEq)]
enum Control {
    Minimize,
    Maximize,
    Restore,
    Close,
}

impl Control {
    fn label(self) -> &'static str {
        match self {
            Self::Minimize => "Réduire",
            Self::Maximize => "Agrandir",
            Self::Restore => "Restaurer",
            Self::Close => "Fermer",
        }
    }
}

/// La fenêtre telle que le système la décrit.
struct Window {
    rect: egui::Rect,
    maximized: bool,
    fullscreen: bool,
    focused: bool,
}

impl Window {
    fn read(ctx: &egui::Context) -> Self {
        ctx.input(|i| {
            let v = i.viewport();
            Self {
                rect: i.content_rect(),
                maximized: v.maximized.unwrap_or(false),
                fullscreen: v.fullscreen.unwrap_or(false),
                focused: v.focused.unwrap_or(true),
            }
        })
    }

    fn buttons(&self) -> egui::Rect {
        egui::Rect::from_min_max(
            Pos2::new(self.rect.right() - 3.0 * BUTTON, self.rect.top()),
            Pos2::new(self.rect.right(), self.rect.top() + navbar::HEIGHT),
        )
    }

    /// Bord sous le pointeur : il l'emporte sur la barre, mais jamais sur les
    /// trois boutons.
    fn edge(&self, ctx: &egui::Context) -> Option<ResizeDirection> {
        ctx.pointer_latest_pos()
            .filter(|p| !self.maximized && !self.fullscreen && !self.buttons().contains(*p))
            .and_then(|p| resize_direction(self.rect, p))
    }
}

/// Les trois boutons au bout de `bar`, dont le reste déplace la fenêtre. À
/// appeler avant de poser autre chose sur la barre. Rend la largeur prise :
/// rien en plein écran.
pub(super) fn controls(ui: &egui::Ui, bar: egui::Rect) -> f32 {
    let ctx = ui.ctx().clone();
    let window = Window::read(&ctx);
    if window.fullscreen {
        return 0.0;
    }
    let buttons = window.buttons();
    let handle = ui.interact(
        bar.with_max_x(buttons.left()),
        ui.id().with("move"),
        egui::Sense::click_and_drag(),
    );
    if window.edge(&ctx).is_none() {
        if handle.double_clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!window.maximized));
        } else if handle.drag_started_by(egui::PointerButton::Primary) {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
    }
    let middle = if window.maximized {
        Control::Restore
    } else {
        Control::Maximize
    };
    for (k, control) in [Control::Minimize, middle, Control::Close]
        .into_iter()
        .enumerate()
    {
        let rect = egui::Rect::from_min_size(
            buttons.min + Vec2::new(k as f32 * BUTTON, 0.0),
            Vec2::new(BUTTON, buttons.height()),
        );
        if control_button(ui, rect, k, control, window.focused) {
            ctx.send_viewport_cmd(match control {
                Control::Minimize => ViewportCommand::Minimized(true),
                Control::Maximize => ViewportCommand::Maximized(true),
                Control::Restore => ViewportCommand::Maximized(false),
                Control::Close => ViewportCommand::Close,
            });
        }
    }
    buttons.width()
}

/// Bords de la fenêtre : la redimensionner, et un filet qui la détache de ce
/// qui est derrière. Rien si elle occupe tout l'écran.
pub(super) fn edges(root_ui: &egui::Ui) {
    let ctx = root_ui.ctx();
    let window = Window::read(ctx);
    if let Some(direction) = window.edge(ctx) {
        ctx.set_cursor_icon(resize_cursor(direction));
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(direction));
        }
    }
    if !window.maximized && !window.fullscreen {
        ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("window_border"),
        ))
        .rect_stroke(
            window.rect,
            CornerRadius::ZERO,
            Stroke::new(1.0, theme::control_stroke(root_ui.visuals().dark_mode)),
            egui::StrokeKind::Inside,
        );
    }
}

/// Bouton plat, sur toute la hauteur de la barre ; rouge au survol pour
/// fermer, gris pour les autres.
fn control_button(
    ui: &egui::Ui,
    rect: egui::Rect,
    k: usize,
    control: Control,
    focused: bool,
) -> bool {
    let dark = ui.visuals().dark_mode;
    let response = ui.interact(rect, ui.id().with(("control", k)), egui::Sense::click());
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, control.label()));
    let pressed = response.is_pointer_button_down_on();
    let hovered = response.hovered();
    let base = theme::canvas(dark);
    let fill = match (control, hovered) {
        (_, false) => base,
        (Control::Close, true) if pressed => theme::mix(CLOSE, base, 0.2),
        (Control::Close, true) => CLOSE,
        (_, true) => theme::mix(base, theme::text(dark), if pressed { 0.14 } else { 0.08 }),
    };
    let ink = if control == Control::Close && hovered {
        Color32::WHITE
    } else if focused || hovered {
        theme::text(dark)
    } else {
        theme::muted(dark)
    };
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::ZERO, fill);
    paint_icon(painter, rect.center(), control, ink);
    response.on_hover_text(control.label()).clicked()
}

/// Pictogrammes au trait fin, dans un carré de dix pixels.
fn paint_icon(painter: &egui::Painter, center: Pos2, control: Control, ink: Color32) {
    let stroke = Stroke::new(1.0, ink);
    let c = Pos2::new(center.x.floor() + 0.5, center.y.floor() + 0.5);
    let at = |x: f32, y: f32| c + Vec2::new(x, y);
    let square = |a: Pos2, b: Pos2| {
        painter.rect_stroke(
            egui::Rect::from_min_max(a, b),
            CornerRadius::ZERO,
            stroke,
            egui::StrokeKind::Middle,
        );
    };
    match control {
        Control::Minimize => {
            painter.line_segment([at(-5.0, 0.0), at(5.0, 0.0)], stroke);
        }
        Control::Maximize => square(at(-5.0, -5.0), at(5.0, 5.0)),
        Control::Restore => {
            square(at(-5.0, -3.0), at(3.0, 5.0));
            // La fenêtre de derrière : seul ce qui dépasse se voit.
            painter.add(egui::Shape::line(
                vec![
                    at(-3.0, -3.0),
                    at(-3.0, -5.0),
                    at(5.0, -5.0),
                    at(5.0, 3.0),
                    at(3.0, 3.0),
                ],
                stroke,
            ));
        }
        Control::Close => {
            painter.line_segment([at(-5.0, -5.0), at(5.0, 5.0)], stroke);
            painter.line_segment([at(5.0, -5.0), at(-5.0, 5.0)], stroke);
        }
    }
}

/// Bord ou coin de la fenêtre sous le pointeur.
fn resize_direction(window: egui::Rect, p: Pos2) -> Option<ResizeDirection> {
    if !window.contains(p) {
        return None;
    }
    let north = p.y < window.top() + EDGE;
    let south = p.y > window.bottom() - EDGE;
    let west = p.x < window.left() + EDGE;
    let east = p.x > window.right() - EDGE;
    Some(match (north, south, west, east) {
        (true, _, true, _) => ResizeDirection::NorthWest,
        (true, _, _, true) => ResizeDirection::NorthEast,
        (_, true, true, _) => ResizeDirection::SouthWest,
        (_, true, _, true) => ResizeDirection::SouthEast,
        (true, ..) => ResizeDirection::North,
        (_, true, ..) => ResizeDirection::South,
        (_, _, true, _) => ResizeDirection::West,
        (_, _, _, true) => ResizeDirection::East,
        _ => return None,
    })
}

fn resize_cursor(direction: ResizeDirection) -> CursorIcon {
    match direction {
        ResizeDirection::North | ResizeDirection::South => CursorIcon::ResizeVertical,
        ResizeDirection::East | ResizeDirection::West => CursorIcon::ResizeHorizontal,
        ResizeDirection::NorthWest | ResizeDirection::SouthEast => CursorIcon::ResizeNwSe,
        ResizeDirection::NorthEast | ResizeDirection::SouthWest => CursorIcon::ResizeNeSw,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bords_et_coins_de_la_fenetre() {
        let window = egui::Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 700.0));
        let at = |x, y| resize_direction(window, Pos2::new(x, y));
        assert_eq!(at(500.0, 300.0), None);
        assert_eq!(at(1.0, 300.0), Some(ResizeDirection::West));
        assert_eq!(at(999.0, 300.0), Some(ResizeDirection::East));
        assert_eq!(at(500.0, 1.0), Some(ResizeDirection::North));
        assert_eq!(at(500.0, 699.0), Some(ResizeDirection::South));
        assert_eq!(at(1.0, 1.0), Some(ResizeDirection::NorthWest));
        assert_eq!(at(999.0, 699.0), Some(ResizeDirection::SouthEast));
        assert_eq!(at(1200.0, 300.0), None);
    }
}
