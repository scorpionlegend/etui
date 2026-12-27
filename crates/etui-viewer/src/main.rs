use std::path::PathBuf;
use std::time::SystemTime;

use etui::prelude::*;
use etui::platform::platform::{Platform, PlatformApp, PlatformCtx};
use etui::platform::window::{PlatformError, WindowOptions};
use etui::render::scene::Scene;
use etui_backend_winit::WinitPlatform;
use etui_markup::{Registry, lower_with_bindings, parse, Bindings};

struct ViewerApp {
    window: Option<WindowId>,
    path: PathBuf,
    modified: Option<SystemTime>,
    text: SimpleTextSystem,
}

impl ViewerApp {
    fn new(path: PathBuf) -> Self {
        let modified = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        Self { window: None, path, modified, text: SimpleTextSystem::default() }
    }

    fn reload_if_changed(&mut self, ctx: &mut PlatformCtx<'_>, window: WindowId) {
        let m = std::fs::metadata(&self.path).and_then(|m| m.modified()).ok();
        if m != self.modified {
            self.modified = m;
            if let Some(win) = ctx.window_mut(window) { win.request_redraw(); }
        }
    }

    fn build_root(&self) -> WidgetNode {
        let src = match std::fs::read_to_string(&self.path) {
            Ok(s) => s,
            Err(e) => return WidgetNode::new(Label::new(format!("Failed to read {}: {e}", self.path.display()))),
        };
        let parsed = parse(&src);
        let lowered = lower_with_bindings(&parsed.document, &Registry::builtin(), &Bindings::new());
        if !parsed.errors.is_empty() || !lowered.errors.is_empty() {
            let mut lines = Vec::new();
            for err in parsed.errors.iter().chain(lowered.errors.iter()) {
                let (line, col) = err.line_column(&src);
                lines.push(format!("{}:{}: {}", line, col, err.message));
            }
            return WidgetNode::new(Panel::new()).child(WidgetNode::new(Label::new(lines.join("\n")).with_wrap(true)));
        }
        match lowered.roots.len() {
            0 => WidgetNode::new(Label::new("Empty .etui document")),
            1 => lowered.roots.into_iter().next().unwrap(),
            _ => {
                let mut col = WidgetNode::new(Column::new(8.0));
                for r in lowered.roots { col = col.child(r); }
                col
            }
        }
    }
}

impl PlatformApp for ViewerApp {
    fn resumed(&mut self, ctx: &mut PlatformCtx<'_>) {
        if self.window.is_none() {
            let id = ctx.create_window(WindowOptions {
                title: format!("ETUI Viewer - {}", self.path.display()),
                size: Size::new(1000.0, 700.0),
                ..WindowOptions::default()
            }).expect("create window");
            self.window = Some(id);
        }
    }

    fn event(&mut self, ctx: &mut PlatformCtx<'_>, window: WindowId, _event: &Event) {
        self.reload_if_changed(ctx, window);
    }

    fn redraw(&mut self, ctx: &mut PlatformCtx<'_>, window: WindowId) -> std::result::Result<Scene, PlatformError> {
        let (size, scale) = if let Some(win) = ctx.window_mut(window) {
            (win.size(), win.scale_factor())
        } else {
            (Size::new(1000.0, 700.0), 1.0)
        };
        let root = self.build_root();
        let theme = Theme::light();
        let mut tree = WidgetTree::new(root);
        tree.layout(&mut self.text, &theme, size, scale);
        let mut scene = Scene::new();
        tree.paint(&mut scene, &mut self.text, &theme, scale);
        Ok(scene)
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let Some(path) = args.next() else {
        eprintln!("usage: etui-viewer <file.etui>");
        std::process::exit(2);
    };
    let mut platform = WinitPlatform::new();
    let mut app = ViewerApp::new(PathBuf::from(path));
    if let Err(e) = platform.run(&mut app) {
        eprintln!("viewer error: {e}");
        std::process::exit(1);
    }
}