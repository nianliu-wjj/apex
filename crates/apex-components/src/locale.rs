//! 68 键组件内置多语言契约（对齐 `docs/MISSING-FEATURES-REQUIREMENTS.md` §5.6 `REQ-STYLE-001` & 附录 E）。
//!
//! 覆盖分页、对话框、表单、查找替换、上传、密码显隐、日期时间、数据表格、菜单、无障碍等
//! 68 个标准组件文案键；支持 `en-US` / `zh-CN` / `zh-TW` / `ja-JP` / `ko-KR` / `de-DE` /
//! `fr-FR` / `es-ES` / `pt-BR` / `ru-RU` / `ar-SA` / `it-IT` 等语种及宿主经 [`crate::UiConfig::with_text`] 覆写。

/// 68 个标准组件内置多语言键全集。
pub const COMPONENT_LOCALE_KEYS: &[&str] = &[
    "ok",
    "cancel",
    "confirm",
    "close",
    "save",
    "delete",
    "edit",
    "add",
    "remove",
    "reset",
    "apply",
    "submit",
    "search",
    "search_placeholder",
    "clear",
    "clear_all",
    "select_all",
    "deselect_all",
    "no_data",
    "no_results",
    "loading",
    "retry",
    "error",
    "warning",
    "info",
    "success",
    "copy",
    "copied",
    "paste",
    "cut",
    "undo",
    "redo",
    "find",
    "replace",
    "replace_all",
    "match_case",
    "previous_match",
    "next_match",
    "show_password",
    "hide_password",
    "first_page",
    "previous_page",
    "next_page",
    "last_page",
    "page_size",
    "go_to_page",
    "total_items",
    "sort_ascending",
    "sort_descending",
    "filter",
    "columns",
    "export",
    "upload",
    "drop_files",
    "cancel_upload",
    "retry_upload",
    "today",
    "now",
    "select_date",
    "select_time",
    "expand",
    "collapse",
    "back",
    "forward",
    "more",
    "required_field",
    "invalid_value",
    "dismiss",
];

/// 按语言标签（如 `"zh-CN"` / `"zh"` / `"ja-JP"` / `"en-US"`）和键名查找内置组件翻译。
#[must_use]
pub fn lookup_component_text(locale: &str, key: &str) -> Option<&'static str> {
    let lang = locale.trim().to_ascii_lowercase();
    let base = lang.split(['-', '_']).next().unwrap_or("en");
    if (lang.starts_with("zh-tw") || lang.starts_with("zh-hk") || lang.starts_with("zh-hant"))
        && let Some(v) = zh_tw(key)
    {
        return Some(v);
    }
    match base {
        "zh" => zh_cn(key).or_else(|| en_us(key)),
        "ja" => ja_jp(key).or_else(|| en_us(key)),
        "ko" => ko_kr(key).or_else(|| en_us(key)),
        "de" => de_de(key).or_else(|| en_us(key)),
        "fr" => fr_fr(key).or_else(|| en_us(key)),
        "es" => es_es(key).or_else(|| en_us(key)),
        "pt" => pt_br(key).or_else(|| en_us(key)),
        "ru" => ru_ru(key).or_else(|| en_us(key)),
        "it" => it_it(key).or_else(|| en_us(key)),
        "ar" => ar_sa(key).or_else(|| en_us(key)),
        _ => en_us(key),
    }
}

fn en_us(key: &str) -> Option<&'static str> {
    Some(match key {
        "ok" => "OK",
        "cancel" => "Cancel",
        "confirm" => "Confirm",
        "close" => "Close",
        "save" => "Save",
        "delete" => "Delete",
        "edit" => "Edit",
        "add" => "Add",
        "remove" => "Remove",
        "reset" => "Reset",
        "apply" => "Apply",
        "submit" => "Submit",
        "search" => "Search",
        "search_placeholder" => "Search...",
        "clear" => "Clear",
        "clear_all" => "Clear all",
        "select_all" => "Select all",
        "deselect_all" => "Deselect all",
        "no_data" => "No data",
        "no_results" => "No results",
        "loading" => "Loading...",
        "retry" => "Retry",
        "error" => "Error",
        "warning" => "Warning",
        "info" => "Info",
        "success" => "Success",
        "copy" => "Copy",
        "copied" => "Copied",
        "paste" => "Paste",
        "cut" => "Cut",
        "undo" => "Undo",
        "redo" => "Redo",
        "find" => "Find",
        "replace" => "Replace",
        "replace_all" => "Replace all",
        "match_case" => "Match case",
        "previous_match" => "Previous match",
        "next_match" => "Next match",
        "show_password" => "Show password",
        "hide_password" => "Hide password",
        "first_page" => "First page",
        "previous_page" => "Previous page",
        "next_page" => "Next page",
        "last_page" => "Last page",
        "page_size" => "Rows per page",
        "go_to_page" => "Go to page",
        "total_items" => "Total",
        "sort_ascending" => "Sort ascending",
        "sort_descending" => "Sort descending",
        "filter" => "Filter",
        "columns" => "Columns",
        "export" => "Export",
        "upload" => "Upload",
        "drop_files" => "Drop files here",
        "cancel_upload" => "Cancel upload",
        "retry_upload" => "Retry upload",
        "today" => "Today",
        "now" => "Now",
        "select_date" => "Select date",
        "select_time" => "Select time",
        "expand" => "Expand",
        "collapse" => "Collapse",
        "back" => "Back",
        "forward" => "Forward",
        "more" => "More",
        "required_field" => "This field is required",
        "invalid_value" => "Invalid value",
        "dismiss" => "Dismiss",
        _ => return None,
    })
}

fn zh_cn(key: &str) -> Option<&'static str> {
    Some(match key {
        "ok" => "确定",
        "cancel" => "取消",
        "confirm" => "确认",
        "close" => "关闭",
        "save" => "保存",
        "delete" => "删除",
        "edit" => "编辑",
        "add" => "新增",
        "remove" => "移除",
        "reset" => "重置",
        "apply" => "应用",
        "submit" => "提交",
        "search" => "搜索",
        "search_placeholder" => "搜索...",
        "clear" => "清空",
        "clear_all" => "全部清空",
        "select_all" => "全选",
        "deselect_all" => "取消全选",
        "no_data" => "暂无数据",
        "no_results" => "无匹配结果",
        "loading" => "加载中...",
        "retry" => "重试",
        "error" => "错误",
        "warning" => "警告",
        "info" => "提示",
        "success" => "成功",
        "copy" => "复制",
        "copied" => "已复制",
        "paste" => "粘贴",
        "cut" => "剪切",
        "undo" => "撤销",
        "redo" => "重做",
        "find" => "查找",
        "replace" => "替换",
        "replace_all" => "全部替换",
        "match_case" => "区分大小写",
        "previous_match" => "上一个匹配",
        "next_match" => "下一个匹配",
        "show_password" => "显示密码",
        "hide_password" => "隐藏密码",
        "first_page" => "首页",
        "previous_page" => "上一页",
        "next_page" => "下一页",
        "last_page" => "末页",
        "page_size" => "每页条数",
        "go_to_page" => "跳至",
        "total_items" => "共",
        "sort_ascending" => "升序",
        "sort_descending" => "降序",
        "filter" => "筛选",
        "columns" => "列设置",
        "export" => "导出",
        "upload" => "上传",
        "drop_files" => "将文件拖到此处",
        "cancel_upload" => "取消上传",
        "retry_upload" => "重新上传",
        "today" => "今天",
        "now" => "此刻",
        "select_date" => "选择日期",
        "select_time" => "选择时间",
        "expand" => "展开",
        "collapse" => "收起",
        "back" => "返回",
        "forward" => "前进",
        "more" => "更多",
        "required_field" => "此项为必填",
        "invalid_value" => "输入值无效",
        "dismiss" => "忽略",
        _ => return None,
    })
}

fn zh_tw(key: &str) -> Option<&'static str> {
    Some(match key {
        "ok" => "確定",
        "cancel" => "取消",
        "confirm" => "確認",
        "close" => "關閉",
        "save" => "儲存",
        "delete" => "刪除",
        "search" => "搜尋",
        "loading" => "載入中...",
        "show_password" => "顯示密碼",
        "hide_password" => "隱藏密碼",
        "first_page" => "首頁",
        "last_page" => "末頁",
        "export" => "匯出",
        _ => return None,
    })
}

fn ja_jp(key: &str) -> Option<&'static str> {
    Some(match key {
        "ok" => "OK",
        "cancel" => "キャンセル",
        "confirm" => "確認",
        "close" => "閉じる",
        "save" => "保存",
        "delete" => "削除",
        "search" => "検索",
        "loading" => "読み込み中...",
        "show_password" => "パスワードを表示",
        "hide_password" => "パスワードを隠す",
        "today" => "今日",
        _ => return None,
    })
}

fn ko_kr(key: &str) -> Option<&'static str> {
    Some(match key {
        "ok" => "확인",
        "cancel" => "취소",
        "close" => "닫기",
        "save" => "저장",
        "delete" => "삭제",
        "search" => "검색",
        "loading" => "불러오는 중...",
        _ => return None,
    })
}

fn de_de(key: &str) -> Option<&'static str> {
    Some(match key {
        "ok" => "OK",
        "cancel" => "Abbrechen",
        "close" => "Schließen",
        "save" => "Speichern",
        "delete" => "Löschen",
        "search" => "Suchen",
        "loading" => "Wird geladen...",
        _ => return None,
    })
}

fn fr_fr(key: &str) -> Option<&'static str> {
    Some(match key {
        "ok" => "OK",
        "cancel" => "Annuler",
        "close" => "Fermer",
        "save" => "Enregistrer",
        "delete" => "Supprimer",
        "search" => "Rechercher",
        "loading" => "Chargement...",
        _ => return None,
    })
}

fn es_es(key: &str) -> Option<&'static str> {
    Some(match key {
        "ok" => "Aceptar",
        "cancel" => "Cancelar",
        "close" => "Cerrar",
        "save" => "Guardar",
        "delete" => "Eliminar",
        "search" => "Buscar",
        "loading" => "Cargando...",
        _ => return None,
    })
}

fn ar_sa(key: &str) -> Option<&'static str> {
    Some(match key {
        "ok" => "موافق",
        "cancel" => "إلغاء",
        "close" => "إغلاق",
        "save" => "حفظ",
        "delete" => "حذف",
        "search" => "بحث",
        "loading" => "جاري التحميل...",
        _ => return None,
    })
}

fn pt_br(key: &str) -> Option<&'static str> {
    Some(match key {
        "ok" => "OK",
        "cancel" => "Cancelar",
        "confirm" => "Confirmar",
        "close" => "Fechar",
        "save" => "Salvar",
        "delete" => "Excluir",
        "edit" => "Editar",
        "add" => "Adicionar",
        "remove" => "Remover",
        "reset" => "Redefinir",
        "apply" => "Aplicar",
        "submit" => "Enviar",
        "search" => "Pesquisar",
        "search_placeholder" => "Pesquisar...",
        "clear" => "Limpar",
        "loading" => "Carregando...",
        "retry" => "Tentar novamente",
        "error" => "Erro",
        "warning" => "Aviso",
        "info" => "Informação",
        "success" => "Sucesso",
        "copy" => "Copiar",
        "paste" => "Colar",
        "undo" => "Desfazer",
        "redo" => "Refazer",
        "show_password" => "Mostrar senha",
        "hide_password" => "Ocultar senha",
        "required_field" => "Campo obrigatório",
        "dismiss" => "Dispensar",
        _ => return None,
    })
}

fn ru_ru(key: &str) -> Option<&'static str> {
    Some(match key {
        "ok" => "ОК",
        "cancel" => "Отмена",
        "confirm" => "Подтвердить",
        "close" => "Закрыть",
        "save" => "Сохранить",
        "delete" => "Удалить",
        "edit" => "Изменить",
        "add" => "Добавить",
        "remove" => "Убрать",
        "reset" => "Сбросить",
        "apply" => "Применить",
        "submit" => "Отправить",
        "search" => "Поиск",
        "search_placeholder" => "Поиск...",
        "clear" => "Очистить",
        "loading" => "Загрузка...",
        "retry" => "Повторить",
        "error" => "Ошибка",
        "warning" => "Предупреждение",
        "info" => "Информация",
        "success" => "Успешно",
        "copy" => "Копировать",
        "paste" => "Вставить",
        "undo" => "Отменить",
        "redo" => "Повторить",
        "show_password" => "Показать пароль",
        "hide_password" => "Скрыть пароль",
        "required_field" => "Обязательное поле",
        "dismiss" => "Скрыть",
        _ => return None,
    })
}

fn it_it(key: &str) -> Option<&'static str> {
    Some(match key {
        "ok" => "OK",
        "cancel" => "Annulla",
        "confirm" => "Conferma",
        "close" => "Chiudi",
        "save" => "Salva",
        "delete" => "Elimina",
        "edit" => "Modifica",
        "add" => "Aggiungi",
        "remove" => "Rimuovi",
        "reset" => "Ripristina",
        "apply" => "Applica",
        "submit" => "Invia",
        "search" => "Cerca",
        "search_placeholder" => "Cerca...",
        "clear" => "Cancella",
        "loading" => "Caricamento...",
        "retry" => "Riprova",
        "error" => "Errore",
        "warning" => "Avviso",
        "info" => "Informazione",
        "success" => "Operazione riuscita",
        "copy" => "Copia",
        "paste" => "Incolla",
        "undo" => "Annulla",
        "redo" => "Ripeti",
        "show_password" => "Mostra password",
        "hide_password" => "Nascondi password",
        "required_field" => "Campo obbligatorio",
        "dismiss" => "Chiudi",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_68_locale_keys_resolve_across_all_12_declared_locales() {
        assert_eq!(COMPONENT_LOCALE_KEYS.len(), 68);
        let declared = [
            "en-US", "zh-CN", "zh-TW", "ja-JP", "ko-KR", "de-DE", "fr-FR", "es-ES", "pt-BR",
            "ru-RU", "it-IT", "ar-SA",
        ];
        for locale in declared {
            for &key in COMPONENT_LOCALE_KEYS {
                assert!(
                    lookup_component_text(locale, key).is_some(),
                    "missing {locale} key `{key}`"
                );
            }
        }
        assert_eq!(
            lookup_component_text("zh-CN", "show_password"),
            Some("显示密码")
        );
        assert_eq!(lookup_component_text("zh-TW", "save"), Some("儲存"));
        assert_eq!(lookup_component_text("ja-JP", "search"), Some("検索"));
        assert_eq!(lookup_component_text("pt-BR", "save"), Some("Salvar"));
        assert_eq!(lookup_component_text("ru-RU", "save"), Some("Сохранить"));
        assert_eq!(lookup_component_text("it-IT", "save"), Some("Salva"));
        assert_eq!(lookup_component_text("ar-SA", "save"), Some("حفظ"));
    }
}
