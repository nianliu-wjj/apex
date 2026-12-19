use apex::components::{Element, Ui};
use apex::core::PhysicalSize;
use apex::reactive::Reactive;
use apex::runtime::{Scene, ViewHost};
use apex_test::SceneQuery;

pub struct View {
    pub host: ViewHost,
    pub scene: Scene,
}

impl View {
    pub fn new(graph: Reactive, build: impl Fn() -> Element + 'static) -> anyhow::Result<Self> {
        let mut view = Self {
            host: ViewHost::new(graph, build),
            scene: Scene::default(),
        };
        view.sync()?;
        Ok(view)
    }

    pub fn sync(&mut self) -> anyhow::Result<()> {
        Ok(self
            .host
            .sync(&mut self.scene, PhysicalSize::new(1080, 1000), 1.0)?)
    }

    pub fn ui(&self) -> anyhow::Result<&Ui> {
        self.host
            .ui()
            .ok_or_else(|| anyhow::anyhow!("missing mounted view"))
    }

    pub fn activate(&mut self, key: &str) -> anyhow::Result<()> {
        let ui = self.ui()?;
        let node = ui
            .find_by_key(key)
            .ok_or_else(|| anyhow::anyhow!("missing key {key}"))?;
        anyhow::ensure!(ui.activate(node), "inactive control {key}");
        self.sync()
    }

    pub fn labels(&self) -> anyhow::Result<Vec<String>> {
        let ui = self.ui()?;
        Ok(SceneQuery::new(ui, &self.scene)
            .all_nodes()
            .into_iter()
            .filter_map(|node| ui.label(node).map(str::to_owned))
            .collect())
    }
}
