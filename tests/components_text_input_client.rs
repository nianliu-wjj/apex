//! MyGo `TextInputClient` 拉取式契约回归测试：UTF-16 码元寻址、全文/范围查询、
//! marked 与 selection 读写、范围替换报告、只读拒写，以及 stale adapter 隔离。

use anyhow::{Result, anyhow};
use apex::components::{TextInputClient, TextInputError, Utf16Index};

fn index(units: usize) -> Utf16Index {
    Utf16Index::new(units)
}

#[test]
fn utf16_addressing_differs_from_utf8_and_counts_astral_pairs() {
    // "a😀b" = 1 + 2 + 1 = 4 个 UTF-16 码元，但 1 + 4 + 1 = 6 个 UTF-8 字节。
    let (client, adapter) = TextInputClient::new("a😀b", false);
    assert_eq!(client.len(), index(4));
    assert_eq!(client.text().len(), 6, "UTF-8 byte length must differ");
    assert_eq!(adapter.len().unwrap_or_default(), index(4));

    // 按码元切片：0..1 = "a"，1..3 = "😀"，3..4 = "b"。
    assert_eq!(adapter.slice(index(0), index(1)).unwrap_or_default(), "a");
    assert_eq!(adapter.slice(index(1), index(3)).unwrap_or_default(), "😀");
    assert_eq!(adapter.slice(index(3), index(4)).unwrap_or_default(), "b");
    // 在代理对中间切开应被允许为一次普通切分，但会得到替换字符而非 panic。
    assert!(adapter.slice(index(1), index(2)).is_ok());
}

#[test]
fn out_of_range_and_reversed_ranges_are_rejected() {
    let (_client, adapter) = TextInputClient::new("abc", false);
    assert_eq!(
        adapter.slice(index(0), index(9)),
        Err(TextInputError::OutOfRange)
    );
    assert_eq!(
        adapter.slice(index(2), index(1)),
        Err(TextInputError::OutOfRange)
    );
    assert!(adapter.slice(index(0), index(3)).is_ok());
}

#[test]
fn marked_and_selection_round_trip_with_selection_following_marked_end() {
    let (client, adapter) = TextInputClient::new("hello", false);
    // selection 初始位于末尾。
    assert_eq!(client.selection(), (index(5), index(5)));

    assert!(
        adapter
            .set_marked(Some((index(1), index(3))))
            .unwrap_or(false)
    );
    assert_eq!(client.marked(), Some((index(1), index(3))));
    // 设置 marked 后 selection 自动落在其末端。
    assert_eq!(client.selection(), (index(3), index(3)));

    assert!(adapter.set_selection(index(0), index(2)).unwrap_or(false));
    assert_eq!(client.selection(), (index(0), index(2)));

    // 重复设置相同值不报告变化。
    assert!(!adapter.set_selection(index(0), index(2)).unwrap_or(true));
    // 清除 marked。
    assert!(adapter.set_marked(None).unwrap_or(false));
    assert_eq!(client.marked(), None);
    // 越界 selection 被夹紧而非报错。
    assert!(adapter.set_selection(index(99), index(99)).unwrap_or(false));
    assert_eq!(client.selection(), (index(5), index(5)));
}

#[test]
fn ranged_replacement_reports_actual_inserted_and_selection_ranges() -> Result<()> {
    let (client, adapter) = TextInputClient::new("abcdef", false);
    // 把 "cd" 替换成 "XY"，不显式指定 selection/marked。
    let report = adapter
        .replace(index(2), index(4), "XY", None, None)
        .map_err(|error| anyhow!("first replace failed: {error:?}"))?;
    assert_eq!(client.text(), "abXYef");
    assert_eq!(report.replaced(), (index(2), index(4)));
    assert_eq!(report.inserted(), (index(2), index(4)));
    assert_eq!(report.selection(), (index(4), index(4)));
    assert_eq!(report.marked(), None);

    // 带显式 selection 与 marked 的替换（模拟输入法提交后的状态）。
    let report = adapter
        .replace(
            index(4),
            index(6),
            "ZZZ",
            Some((index(7), index(7))),
            Some((index(4), index(7))),
        )
        .map_err(|error| anyhow!("second replace failed: {error:?}"))?;
    assert_eq!(client.text(), "abXYZZZ");
    assert_eq!(report.selection(), (index(7), index(7)));
    assert_eq!(report.marked(), Some((index(4), index(7))));

    // 代理对被整体替换时不会产生孤立半代理。
    let (emoji, emoji_adapter) = TextInputClient::new("x😀y", false);
    let _ = emoji_adapter.replace(index(1), index(3), "🙂", None, None);
    assert_eq!(emoji.text(), "x🙂y");
    Ok(())
}

#[test]
fn read_only_clients_reject_replacement_but_allow_queries() {
    let (client, adapter) = TextInputClient::new("frozen", true);
    assert_eq!(
        adapter.replace(index(0), index(0), "x", None, None),
        Err(TextInputError::ReadOnly)
    );
    assert_eq!(client.text(), "frozen");
    assert!(adapter.slice(index(0), index(6)).is_ok());
    assert!(adapter.set_selection(index(0), index(3)).unwrap_or(false));
}

#[test]
fn stale_adapters_cannot_read_or_write_after_reissue_or_close() {
    let (client, first) = TextInputClient::new("live", false);
    assert!(first.is_alive());
    assert!(first.len().is_ok());

    // 重新签发 adapter：旧 adapter 必须立即失效。
    let second = client.reissue_adapter();
    assert!(!first.is_alive());
    assert!(second.is_alive());
    assert_eq!(first.len(), Err(TextInputError::StaleClient));
    assert_eq!(
        first.replace(index(0), index(0), "x", None, None),
        Err(TextInputError::StaleClient)
    );
    assert!(second.replace(index(4), index(4), "!", None, None).is_ok());
    assert_eq!(client.text(), "live!");

    // 关闭 client：所有既有 adapter 失效。
    client.close();
    assert!(!second.is_alive());
    assert_eq!(
        second.slice(index(0), index(1)),
        Err(TextInputError::StaleClient)
    );
}
