use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, Window, div};
use meniscus_ui::app::{AppConfig, AppContext, AppHost, MeniscusApp, run_app};

struct TemplateApp;

impl MeniscusApp for TemplateApp {
	fn config() -> AppConfig {
		AppConfig::default()
			.with_app_id("rsuite-app-template")
			.with_title("R-suite App")
	}

	fn init(
		_ctx: &mut AppContext,
		_window: &mut Window,
		_cx: &mut Context<AppHost<Self>>,
	) -> Self {
		Self
	}

	fn render_content(
		&mut self,
		_ctx: &mut AppContext,
		_window: &mut Window,
		_cx: &mut Context<AppHost<Self>>,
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
	run_app::<TemplateApp>();
}
