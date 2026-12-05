//! Binary entry point for the Apex Workbench showcase and real-time FPS telemetry demo.

use apex_workbench::app::{parse_args, run_desktop, run_headless_smoke, usage_text};

fn main() -> anyhow::Result<()> {
    // 若用户显式设置了 APEX_LOG 环境变量则按环境变量配置，否则默认开启 Info 级别结构化日志。
    if std::env::var_os("APEX_LOG").is_some() {
        if apex_log::init_from_env().is_err() {
            let _ = apex_log::init(apex_log::Config::new().with_level(apex_log::Level::Info));
        }
    } else {
        let _ = apex_log::init(apex_log::Config::new().with_level(apex_log::Level::Info));
    }

    let result = run_cli();
    // StderrSink 使用 8KB 缓冲且托管于全局静态 OnceLock，进程退出前统一 flush 确保日志不丢失。
    apex_log::flush();
    result
}

fn run_cli() -> anyhow::Result<()> {
    let config = match parse_args(std::env::args().skip(1)) {
        Ok(cfg) => cfg,
        Err(err) => {
            apex_log::error!(
                target: "apex.workbench.cli",
                error = %err,
                "Failed to parse CLI arguments"
            );
            return Err(err);
        }
    };

    if config.show_help() {
        apex_log::info!(target: "apex.workbench.cli", usage = usage_text(), "CLI usage");
        return Ok(());
    }

    apex_log::info!(
        target: "apex.workbench.cli",
        headless = config.headless(),
        backend = ?config.backend(),
        vsync = config.vsync(),
        mode = config.initial_mode().label(),
        target_hz = config.target_rate().hz(),
        "Launching Apex Workbench"
    );

    if config.headless() {
        let snapshot = run_headless_smoke(&config)?;
        apex_log::info!(
            target: "apex.workbench.cli",
            frames = snapshot.total_frames(),
            avg_ms = snapshot.avg_ms(),
            p95_ms = snapshot.p95_ms(),
            "Apex Workbench headless run exited cleanly"
        );
    } else {
        let stats = run_desktop(&config)?;
        apex_log::info!(
            target: "apex.workbench.cli",
            frames = stats.frames(),
            gpu_submissions = stats.gpu_submissions(),
            "Apex Workbench exited cleanly"
        );
    }

    Ok(())
}
