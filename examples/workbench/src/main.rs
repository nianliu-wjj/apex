//! Binary entry point for the Apex Workbench showcase and real-time FPS telemetry demo.

fn main() -> anyhow::Result<()> {
    // 若用户显式设置了 APEX_LOG 环境变量则按环境变量配置，否则默认开启 Info 级别结构化日志。
    if std::env::var_os("APEX_LOG").is_some() {
        if apex::log::init_from_env().is_err() {
            let _ = apex::log::init(apex::log::Config::new().with_level(apex::log::Level::Info));
        }
    } else {
        let _ = apex::log::init(apex::log::Config::new().with_level(apex::log::Level::Info));
    }

    let result = apex_workbench::app::run_cli();
    // StderrSink 使用 8KB 缓冲且托管于全局静态 OnceLock，进程退出前统一 flush 确保日志不丢失。
    apex::log::flush();
    result
}
