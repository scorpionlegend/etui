//! A convenience wrapper around a widget tree, theme and scale factor.

use etui_core::accessibility::AccessAction;
use etui_core::event::Event;
use etui_core::geometry::Size;
use etui_core::id::WidgetId;
use etui_render::painter::Painter;
use etui_render::text::TextSystem;
use etui_widgets::context::EventServices;
use etui_widgets::node::WidgetNode;
use etui_widgets::theme::Theme;
use etui_widgets::tree::{DispatchOutcome, WidgetTree};

type UiHook = Box<dyn FnMut(&mut WidgetTree) + 'static>;

/// One UI instance: a retained widget tree plus presentation settings.
pub struct Ui {
    tree: WidgetTree,
    theme: Theme,
    scale_factor: f32,
    text_system: Option<Box<dyn TextSystem>>,
    pre_layout_hooks: Vec<UiHook>,
}

impl Ui {
    /// Creates a UI around a root widget.
    #[must_use]
    pub fn new(root: WidgetNode) -> Self {
        Self {
            tree: WidgetTree::new(root),
            theme: Theme::light(),
            scale_factor: 1.0,
            text_system: None,
            pre_layout_hooks: Vec::new(),
        }
    }

    /// Installs a text system used by [`Self::layout_auto`] and [`Self::paint_auto`].
    #[must_use]
    pub fn with_text_system(mut self, text_system: Box<dyn TextSystem>) -> Self {
        self.text_system = Some(text_system);
        self
    }

    /// Sets the text system used by auto layout/paint.
    pub fn set_text_system(&mut self, text_system: Box<dyn TextSystem>) {
        self.text_system = Some(text_system);
    }

    /// Replaces the theme.
    #[must_use]
    pub fn with_theme(mut self, theme: Theme) -> Self {
        self.theme = theme;
        self
    }

    /// Sets the logical-to-physical scale factor.
    #[must_use]
    pub fn with_scale_factor(mut self, scale_factor: f32) -> Self {
        self.scale_factor = scale_factor;
        self
    }

    /// The active theme.
    #[must_use]
    pub fn theme(&self) -> &Theme {
        &self.theme
    }

    /// Replaces the theme without touching the widget tree.
    ///
    /// The next paint uses the new colors; widget identity and layout are
    /// unchanged.
    pub fn set_theme(&mut self, theme: Theme) {
        self.theme = theme;
    }

    /// The active theme, mutably.
    pub fn theme_mut(&mut self) -> &mut Theme {
        &mut self.theme
    }

    /// The widget tree.
    #[must_use]
    pub fn tree(&self) -> &WidgetTree {
        &self.tree
    }

    /// The widget tree, mutably.
    pub fn tree_mut(&mut self) -> &mut WidgetTree {
        &mut self.tree
    }

    /// Adds a hook called before layout (e.g. to sync mounted components).
    pub fn add_pre_layout_hook<F>(&mut self, hook: F)
    where F: FnMut(&mut WidgetTree) + 'static {
        self.pre_layout_hooks.push(Box::new(hook));
    }

    fn run_pre_layout_hooks(&mut self) {
        // run hooks; hooks may mutate tree
        let mut hooks = std::mem::take(&mut self.pre_layout_hooks);
        for hook in &mut hooks { hook(&mut self.tree); }
        self.pre_layout_hooks = hooks;
    }

    /// Measures and arranges the interface for a viewport.
    pub fn layout(&mut self, text: &mut dyn TextSystem, viewport: Size) {
        self.run_pre_layout_hooks();
        self.tree
            .layout(text, &self.theme, viewport, self.scale_factor);
    }

    /// Paints the interface.
    pub fn paint(&mut self, painter: &mut dyn Painter, text: &mut dyn TextSystem) {
        self.tree
            .paint(painter, text, &self.theme, self.scale_factor);
    }

    /// Routes an event.
    pub fn dispatch(&mut self, event: &Event, services: &mut EventServices<'_>) -> DispatchOutcome {
        self.tree.dispatch(event, services)
    }

    /// Routes an accessibility action requested by assistive technology.
    pub fn dispatch_accessibility(
        &mut self,
        id: WidgetId,
        action: AccessAction,
        services: &mut EventServices<'_>,
    ) -> DispatchOutcome {
        self.tree.dispatch_accessibility(id, action, services)
    }

    /// Takes accumulated damage reported by dispatch/blink since last call.
    #[must_use]
    pub fn take_damage(&mut self) -> etui_render::damage::DamageRegion {
        self.tree.take_damage()
    }

    /// Measures and arranges the interface using the installed text system.
    ///
    /// Panics if no text system was installed. Use [`Self::layout`] to pass one explicitly.
    pub fn layout_auto(&mut self, viewport: Size) {
        let text = self.text_system.as_deref_mut().expect("Ui text system not installed; call with_text_system() or use layout()");
        self.tree.layout(text, &self.theme, viewport, self.scale_factor);
    }

    /// Paints the interface using the installed text system.
    ///
    /// Panics if no text system was installed. Use [`Self::paint`] to pass one explicitly.
    pub fn paint_auto(&mut self, painter: &mut dyn Painter) {
        let text = self.text_system.as_deref_mut().expect("Ui text system not installed; call with_text_system() or use paint()");
        self.tree.paint(painter, text, &self.theme, self.scale_factor);
    }
}
