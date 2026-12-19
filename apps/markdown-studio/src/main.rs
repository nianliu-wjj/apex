//! Apex Markdown Studio 二进制薄入口：初始化结构化日志并委托给库层运行。

fn main() -> anyhow::Result<()> {
    if std::env::var_os("APEX_LOG").is_some() {
        let _ = apex::log::init_from_env();
    } else {
        let _ = apex::log::init(apex::log::Config::new().with_level(apex::log::Level::Info));
    }
    let result = apex_app_markdown_studio::run();
    apex::log::flush();
    result
}
