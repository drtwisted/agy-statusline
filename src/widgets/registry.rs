//! Extensible widget registry supporting deterministic lookup, search, and demand resolution.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use crate::config::{Config, GlobalConfig, WidgetInstance};
use crate::ingest::{DataDemand, RenderContext, RenderTarget};
use crate::widgets::contract::{
    RenderEvalOptions, Widget, WidgetCategory, WidgetDescriptor, WidgetOutput,
};

/// Errors produced when registering widgets into [`WidgetRegistry`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegistryError {
    /// Attempted to register a widget with an empty or whitespace-only ID.
    EmptyWidgetId,
    /// Attempted to register a widget whose ID is already present in the registry.
    DuplicateWidgetId(String),
}

impl fmt::Display for RegistryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyWidgetId => f.write_str("widget descriptor ID must not be empty"),
            Self::DuplicateWidgetId(id) => {
                write!(f, "widget ID {id:?} is already registered")
            }
        }
    }
}

impl std::error::Error for RegistryError {}

/// Deterministic registry of built-in and custom v2 [`Widget`] implementations.
#[derive(Default)]
pub struct WidgetRegistry {
    widgets: Vec<Arc<dyn Widget>>,
    index_by_id: BTreeMap<&'static str, usize>,
}

impl fmt::Debug for WidgetRegistry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let ids: Vec<&'static str> = self.widgets.iter().map(|w| w.descriptor().id).collect();
        f.debug_struct("WidgetRegistry").field("ids", &ids).finish()
    }
}

impl WidgetRegistry {
    /// Creates an empty [`WidgetRegistry`] with no registered widgets.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a [`WidgetRegistry`] pre-populated with all built-in widgets.
    ///
    /// Built-in catalog widgets are added in Wave 5 Phases 2–4; in Phase 1 this returns an
    /// empty registry ready for built-in or custom v2 registrations.
    #[must_use]
    pub fn with_builtins() -> Self {
        Self::new()
    }

    /// Registers a widget instance, rejecting empty or duplicate widget IDs.
    pub fn register<W: Widget + 'static>(&mut self, widget: W) -> Result<(), RegistryError> {
        self.register_arc(Arc::new(widget))
    }

    /// Registers a shared [`Arc<dyn Widget>`], rejecting empty or duplicate widget IDs.
    pub fn register_arc(&mut self, widget: Arc<dyn Widget>) -> Result<(), RegistryError> {
        let id = widget.descriptor().id;
        if id.trim().is_empty() {
            return Err(RegistryError::EmptyWidgetId);
        }
        if self.index_by_id.contains_key(id) {
            return Err(RegistryError::DuplicateWidgetId(id.to_owned()));
        }
        let idx = self.widgets.len();
        self.widgets.push(widget);
        self.index_by_id.insert(id, idx);
        Ok(())
    }

    /// Returns the registered [`Widget`] matching `id`, if any.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&dyn Widget> {
        self.index_by_id
            .get(id)
            .and_then(|&idx| self.widgets.get(idx))
            .map(AsRef::as_ref)
    }

    /// Returns the static [`WidgetDescriptor`] matching `id`, if any.
    #[must_use]
    pub fn descriptor(&self, id: &str) -> Option<&'static WidgetDescriptor> {
        self.get(id).map(Widget::descriptor)
    }

    /// Returns all registered widget descriptors in deterministic registration order.
    #[must_use]
    pub fn all_descriptors(&self) -> Vec<&'static WidgetDescriptor> {
        self.widgets.iter().map(|w| w.descriptor()).collect()
    }

    /// Returns all registered widget descriptors belonging to `category`.
    #[must_use]
    pub fn by_category(&self, category: WidgetCategory) -> Vec<&'static WidgetDescriptor> {
        self.widgets
            .iter()
            .map(|w| w.descriptor())
            .filter(|desc| desc.category == category)
            .collect()
    }

    /// Performs a case-insensitive substring search across ID, display name, description,
    /// and keywords. Empty or whitespace-only queries return all descriptors.
    #[must_use]
    pub fn search(&self, query: &str) -> Vec<&'static WidgetDescriptor> {
        let needle = query.trim().to_ascii_lowercase();
        if needle.is_empty() {
            return self.all_descriptors();
        }

        self.widgets
            .iter()
            .map(|w| w.descriptor())
            .filter(|desc| {
                desc.id.to_ascii_lowercase().contains(&needle)
                    || desc.display_name.to_ascii_lowercase().contains(&needle)
                    || desc.description.to_ascii_lowercase().contains(&needle)
                    || desc
                        .keywords
                        .iter()
                        .any(|kw| kw.to_ascii_lowercase().contains(&needle))
            })
            .collect()
    }

    /// Returns the number of registered widgets.
    #[must_use]
    pub fn len(&self) -> usize {
        self.widgets.len()
    }

    /// Returns `true` when no widgets are registered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.widgets.is_empty()
    }

    /// Computes aggregate [`DataDemand`] for `config` and `target` by combining built-in
    /// static demand rules with per-widget [`Widget::demand`] from registered widgets.
    #[must_use]
    pub fn demand_for_config(&self, config: &Config, target: RenderTarget) -> DataDemand {
        let mut demand = DataDemand::from_config(config, target);

        match target {
            RenderTarget::StatusLine => {
                for line in &config.lines {
                    for instance in &line.widgets {
                        if let Some(widget) = self.get(&instance.widget_type) {
                            demand.merge(&widget.demand(instance));
                        }
                    }
                }
            }
            RenderTarget::Title => {
                for instance in &config.title.widgets {
                    if let Some(widget) = self.get(&instance.widget_type) {
                        demand.merge(&widget.demand(instance));
                    }
                }
            }
        }

        demand
    }

    /// Renders `instance` via the matching registered widget, returning [`WidgetOutput::Hidden`]
    /// if the widget type is unknown.
    #[must_use]
    pub fn render_widget(
        &self,
        ctx: &RenderContext,
        instance: &WidgetInstance,
        globals: &GlobalConfig,
        eval: RenderEvalOptions,
    ) -> WidgetOutput {
        self.get(&instance.widget_type)
            .map_or(WidgetOutput::Hidden, |widget| {
                widget.render(ctx, instance, globals, eval)
            })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::config::{LineConfig, TitleConfig};
    use crate::ingest::{PayloadDecodeStatus, StdinPayload};
    use crate::widgets::contract::{OutputSpan, RenderedSegment, WidgetCapabilities};

    struct StubCustomWidget;

    static STUB_DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
        id: "pr_status",
        display_name: "PR Status",
        description: "Displays open pull request CI state.",
        category: WidgetCategory::GitVcs,
        keywords: &["github", "pull-request", "ci"],
        options: &[],
        supported_hide_conditions: &[],
        capabilities: WidgetCapabilities::NONE,
    };

    impl Widget for StubCustomWidget {
        fn descriptor(&self) -> &'static WidgetDescriptor {
            &STUB_DESCRIPTOR
        }

        fn demand(&self, _instance: &WidgetInstance) -> DataDemand {
            DataDemand {
                git_core: true,
                custom_collectors: BTreeSet::from(["pr_status".to_owned()]),
                ..DataDemand::default()
            }
        }

        fn render(
            &self,
            ctx: &RenderContext,
            _instance: &WidgetInstance,
            _globals: &GlobalConfig,
            _eval: RenderEvalOptions,
        ) -> WidgetOutput {
            let text = ctx
                .extension("pr_status")
                .and_then(|v| v.get("summary"))
                .and_then(|v| v.as_str())
                .unwrap_or("PR #42");
            WidgetOutput::Visible(RenderedSegment::new(vec![OutputSpan::value(text)]))
        }
    }

    struct SecondWidget;

    static SECOND_DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
        id: "weather_chip",
        display_name: "Weather",
        description: "Shows local forecast.",
        category: WidgetCategory::WorkspaceHost,
        keywords: &["forecast", "temp"],
        options: &[],
        supported_hide_conditions: &[],
        capabilities: WidgetCapabilities::NONE,
    };

    impl Widget for SecondWidget {
        fn descriptor(&self) -> &'static WidgetDescriptor {
            &SECOND_DESCRIPTOR
        }

        fn render(
            &self,
            _ctx: &RenderContext,
            _instance: &WidgetInstance,
            _globals: &GlobalConfig,
            _eval: RenderEvalOptions,
        ) -> WidgetOutput {
            WidgetOutput::Hidden
        }
    }

    #[test]
    fn registry_rejects_duplicates_and_supports_lookup_category_search_and_demand() {
        let mut registry = WidgetRegistry::with_builtins();
        assert!(registry.is_empty());

        registry.register(StubCustomWidget).unwrap();
        registry.register(SecondWidget).unwrap();
        assert_eq!(registry.len(), 2);

        let dup = registry.register(StubCustomWidget);
        assert_eq!(
            dup,
            Err(RegistryError::DuplicateWidgetId("pr_status".to_owned()))
        );

        assert!(registry.get("pr_status").is_some());
        assert_eq!(registry.descriptor("pr_status").unwrap().id, "pr_status");
        assert!(registry.get("nonexistent").is_none());

        let git_widgets = registry.by_category(WidgetCategory::GitVcs);
        assert_eq!(git_widgets.len(), 1);
        assert_eq!(git_widgets[0].id, "pr_status");

        assert_eq!(registry.search("").len(), 2);
        assert_eq!(registry.search("PULL-REQUEST").len(), 1);
        assert_eq!(registry.search("forecast")[0].id, "weather_chip");
        assert!(registry.search("no-match").is_empty());

        let cfg = Config {
            lines: vec![LineConfig {
                widgets: vec![WidgetInstance::new("pr_status")],
                ..LineConfig::default()
            }],
            title: TitleConfig {
                widgets: vec![WidgetInstance::new("weather_chip")],
                ..TitleConfig::default()
            },
            ..Config::default()
        };

        let status_demand = registry.demand_for_config(&cfg, RenderTarget::StatusLine);
        assert!(status_demand.git_core);
        assert!(status_demand.custom_collectors.contains("pr_status"));

        let title_demand = registry.demand_for_config(&cfg, RenderTarget::Title);
        assert!(title_demand.is_empty());

        let mut ctx = RenderContext::new(
            StdinPayload::default(),
            PayloadDecodeStatus::Valid,
            1_700_000_000_000,
        );
        ctx.insert_extension("pr_status", serde_json::json!({ "summary": "PR #99 OK" }));
        let out = registry.render_widget(
            &ctx,
            &WidgetInstance::new("pr_status"),
            &GlobalConfig::default(),
            RenderEvalOptions::default(),
        );
        assert_eq!(out.plain_text(), "PR #99 OK");

        let unknown = registry.render_widget(
            &ctx,
            &WidgetInstance::new("unknown_widget"),
            &GlobalConfig::default(),
            RenderEvalOptions::default(),
        );
        assert!(unknown.is_hidden());
    }

    #[test]
    fn registry_rejects_empty_and_whitespace_widget_ids() {
        struct EmptyIdWidget;
        static EMPTY_DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
            id: "",
            display_name: "Empty",
            description: "Invalid empty ID widget.",
            category: WidgetCategory::WorkspaceHost,
            keywords: &[],
            options: &[],
            supported_hide_conditions: &[],
            capabilities: WidgetCapabilities::NONE,
        };
        impl Widget for EmptyIdWidget {
            fn descriptor(&self) -> &'static WidgetDescriptor {
                &EMPTY_DESCRIPTOR
            }

            fn render(
                &self,
                _ctx: &RenderContext,
                _instance: &WidgetInstance,
                _globals: &GlobalConfig,
                _eval: RenderEvalOptions,
            ) -> WidgetOutput {
                WidgetOutput::Hidden
            }
        }

        struct WhitespaceIdWidget;
        static WHITESPACE_DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
            id: "   \t\n ",
            display_name: "Whitespace",
            description: "Invalid whitespace ID widget.",
            category: WidgetCategory::WorkspaceHost,
            keywords: &[],
            options: &[],
            supported_hide_conditions: &[],
            capabilities: WidgetCapabilities::NONE,
        };
        impl Widget for WhitespaceIdWidget {
            fn descriptor(&self) -> &'static WidgetDescriptor {
                &WHITESPACE_DESCRIPTOR
            }

            fn render(
                &self,
                _ctx: &RenderContext,
                _instance: &WidgetInstance,
                _globals: &GlobalConfig,
                _eval: RenderEvalOptions,
            ) -> WidgetOutput {
                WidgetOutput::Hidden
            }
        }

        let mut registry = WidgetRegistry::new();
        assert_eq!(
            registry.register(EmptyIdWidget),
            Err(RegistryError::EmptyWidgetId)
        );
        assert_eq!(
            registry.register(WhitespaceIdWidget),
            Err(RegistryError::EmptyWidgetId)
        );
        assert!(registry.is_empty());
    }
}
