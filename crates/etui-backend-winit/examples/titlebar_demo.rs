//! Demo: native title-bar overlay with custom ETUI title-bar content.
//!
//! Run with: `cargo run -p etui-backend-winit --example titlebar_demo`

use etui::core::event::{Event, PointerEvent, PointerKind};
use etui::core::geometry::{Rect, Size};
use etui::core::id::WindowId;
use etui::platform::platform::{Platform, PlatformApp, PlatformCtx};
use etui::platform::window::{PlatformError, TitleBarMode, TitleBarOptions, WindowOptions};
use etui::prelude::*;
use etui::render::damage::DamageRegion;
use etui::widgets::{EventServices, TitleBar};
use etui_backend_winit::WinitPlatform;

struct DemoApp {
    window: Option<WindowId>,
    ui: Option<Ui>,
    clicks: u32,
}

impl DemoApp {
    fn new() -> Self {
        Self { window: None, ui: None, clicks: 0 }
    }

    fn build_ui(&self) -> Ui {
        let titlebar = WidgetNode::new(Panel::new().background(Color::rgb(245, 246, 248)).padding(Edges::new(6.0, 12.0, 6.0, 12.0)))
            .child(WidgetNode::new(TitleBar::new().height(40.0)).child(
                WidgetNode::new(Row::new(8.0).align(Align::Center))
                    .child(WidgetNode::new(Label::new("ETUI").with_style(
                        TextStyle::new(13.0).with_weight(700).with_color(Color::rgb(30, 41, 59)),
                    )))
                    .child(WidgetNode::new(Button::new("Project").padding(Edges::new(6.0, 10.0, 6.0, 10.0))))
                    .child(WidgetNode::new(Button::new("main.rs").padding(Edges::new(6.0, 10.0, 6.0, 10.0))))
                    .child(WidgetNode::new(Button::new("+").padding(Edges::new(4.0, 10.0, 4.0, 10.0)))),
            ));

        let body = WidgetNode::new(Panel::new().background(Color::rgb(255, 255, 255)).padding(Edges::all(20.0))).child(
            WidgetNode::new(Column::new(10.0))
                .child(WidgetNode::new(Label::new("Custom title bar demo").with_style(
                    TextStyle::new(24.0).with_weight(700).with_color(Color::rgb(15, 23, 42)),
                )))
                .child(WidgetNode::new(Label::new(
                    "Native window controls remain native. The top strip is ETUI content; when overlay mode is supported, the declared drag rect makes it draggable.",
                ).with_style(TextStyle::new(14.0).with_color(Color::rgb(71, 85, 105)))))
                .child(WidgetNode::new(Label::new(format!("Clicks observed: {}", self.clicks)).with_style(
                    TextStyle::new(13.0).with_color(Color::rgb(51, 65, 85)),
                )))
                .child(WidgetNode::new(Button::new("New tab").padding(Edges::new(8.0, 12.0, 8.0, 12.0)))),
        );

        let root = WidgetNode::new(Column::new(0.0).align(Align::Stretch)).child(titlebar).child(body);
        Ui::new(root)
    }
}

impl PlatformApp for DemoApp {
    fn resumed(&mut self, ctx: &mut PlatformCtx<'_>) {
        if self.window.is_some() {
            return;
        }
        let mut options = WindowOptions::default()
            .with_title("ETUI Title Bar Demo")
            .with_size(Size::new(980.0, 640.0));
        options.title_bar = TitleBarOptions {
            mode: TitleBarMode::OverlayContent,
            content_height: 40.0,
        };
        let id = ctx.create_window(options).expect("create window");
        if let Some(win) = ctx.window_mut(id) {
            let metrics = win.titlebar_metrics();
            eprintln!("titlebar metrics: {metrics:?}");
            if !metrics.overlay_supported {
                eprintln!("Native title-bar overlay unsupported; using native title bar fallback.");
            }
            win.request_redraw();
        }
        self.window = Some(id);
        self.ui = Some(self.build_ui());
    }

    fn event(&mut self, ctx: &mut PlatformCtx<'_>, window: WindowId, event: &Event) {
        let Some(mut ui) = self.ui.take() else { return; };
        let (outcome, clicked) = {
            let Some(win) = ctx.window_mut(window) else { self.ui = Some(ui); return; };
            let mut text = SimpleTextSystem::default();
            let size = win.size();
            let bounds = Rect::new(0.0, 0.0, size.width, size.height);
            ui.layout(&mut text, Size::new(bounds.width, bounds.height));
            let mut services = EventServices::new();
            let outcome = ui.dispatch(event, &mut services);
            let clicked = matches!(event, Event::Pointer(PointerEvent { kind: PointerKind::Down, .. }));
            (outcome, clicked)
        };

        if clicked {
            self.clicks += 1;
            ui = self.build_ui();
            if let Some(win) = ctx.window_mut(window) { win.request_redraw(); }
        } else if outcome.redraw {
            if let Some(win) = ctx.window_mut(window) { win.request_redraw(); }
        }

        if let Some(win) = ctx.window_mut(window) {
            let metrics = win.titlebar_metrics();
            if metrics.overlay_supported {
                let w = win.size().width;
                // Leave left-side interactive controls clickable; drag only the empty title-bar area.
                let drag_start = 280.0_f32.max(metrics.leading_inset);
                let drag = Rect::new(
                    drag_start,
                    0.0,
                    (w - drag_start - metrics.caption_buttons_width).max(0.0),
                    metrics.inset_top.max(40.0),
                );
                win.set_titlebar_drag_rects(&[drag]);
            }
            if let Some(cursor) = outcome.cursor {
                win.set_cursor(cursor);
            }
        }
        self.ui = Some(ui);
    }

    fn redraw(&mut self, ctx: &mut PlatformCtx<'_>, window: WindowId) -> Result<Scene, PlatformError> {
        let (scene, _) = self.redraw_with_damage(ctx, window)?;
        Ok(scene)
    }

    fn redraw_with_damage(
        &mut self,
        ctx: &mut PlatformCtx<'_>,
        window: WindowId,
    ) -> Result<(Scene, DamageRegion), PlatformError> {
        let Some(ui) = &mut self.ui else { return Ok((Scene::default(), DamageRegion::new())); };
        let Some(win) = ctx.window_mut(window) else { return Ok((Scene::default(), DamageRegion::new())); };
        let mut text = SimpleTextSystem::default();
        let size = win.size();
        ui.layout(&mut text, size);
        let mut scene = Scene::default();
        ui.paint(&mut scene, &mut text);

        let metrics = win.titlebar_metrics();
        if metrics.overlay_supported {
            // Leave left-side interactive controls clickable; drag only the empty title-bar area.
            let drag_start = 280.0_f32.max(metrics.leading_inset);
            let drag = Rect::new(
                drag_start,
                0.0,
                (size.width - drag_start - metrics.caption_buttons_width).max(0.0),
                metrics.inset_top.max(40.0),
            );
            win.set_titlebar_drag_rects(&[drag]);
        }

        let damage = ui.take_damage();
        Ok((scene, damage))
    }
}

fn main() -> Result<(), PlatformError> {
    let mut platform = WinitPlatform::new();
    let mut app = DemoApp::new();
    platform.run(&mut app)
}
