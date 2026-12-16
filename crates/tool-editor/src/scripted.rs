//! A renderer for tests: every page it shows comes out as the test wrote
//! it. It keeps the files it was given.

use std::sync::{Arc, Mutex, MutexGuard};

use tool::ToolBundle;

use crate::{NotRendered, RenderReport, Renderer};

pub struct ScriptedRenderer {
    page: Mutex<Result<RenderReport, NotRendered>>,
    rendered: Mutex<Vec<ToolBundle>>,
}

impl ScriptedRenderer {
    pub fn finding_nothing() -> Arc<Self> {
        Self::showing(Ok(RenderReport::default()))
    }

    pub fn showing(page: Result<RenderReport, NotRendered>) -> Arc<Self> {
        Arc::new(ScriptedRenderer {
            page: Mutex::new(page),
            rendered: Mutex::default(),
        })
    }

    pub fn from_now_on(&self, page: Result<RenderReport, NotRendered>) {
        *self.page.lock().unwrap() = page;
    }

    pub fn rendered(&self) -> MutexGuard<'_, Vec<ToolBundle>> {
        self.rendered.lock().unwrap()
    }
}

#[async_trait::async_trait]
impl Renderer for ScriptedRenderer {
    async fn render(&self, files: &ToolBundle) -> Result<RenderReport, NotRendered> {
        self.rendered().push(files.clone());
        self.page.lock().unwrap().clone()
    }
}
