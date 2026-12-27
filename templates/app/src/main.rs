use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, Window, div};
use meniscus_ui::app::{AppConfig, AppContext, AppHost, MeniscusApp, run_app};

struct TemplateApp;

impl Default for TemplateApp {
	fn default() -> Self {
		Self
	}
}

impl MeniscusApp for TemplateApp {
	fn config(&self) -> AppConfig {
		AppConfig::new("rsuite-app-template", "R-suite App")
	}

	fn init(&mut self, _host: &mut AppHost, _cx: &mut Context<Self>) {}

	fn render_content(
		&mut self,
		_app: &AppContext,
		_window: &mut Window,
		_cx: &mut Context<Self>,
	) -> AnyElement {
		div()
			.flex()
			.flex_col()
			.size_full()
			.items_center()
			.justify_center()
			.child("R-suite app template")
			.into_any_element()
	}
}

fn main() {
	run_app(TemplateApp::default);
}
