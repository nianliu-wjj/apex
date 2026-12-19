//! Zero-overhead logging and span macros backed by static [`crate::log::Callsite`] caching.

/// Internal TT-muncher accumulating mixed `key = value`, `key = ?value`, and `key = %value` fields.
#[doc(hidden)]
#[macro_export]
macro_rules! __apex_log_munch {
    // Base case: format literal with trailing arguments.
    (
        @target $target:expr,
        @level $level:expr,
        @fields [$($field:expr),*],
        $fmt:literal $(, $arg:expr)* $(,)?
    ) => {{
        const __APEX_LEVEL: $crate::log::Level = $level;
        if (__APEX_LEVEL as u8) <= ($crate::log::STATIC_MAX_LEVEL as u8) {
            static __APEX_CALLSITE: $crate::log::Callsite =
                $crate::log::Callsite::new(__APEX_LEVEL, $target, file!(), line!());
            if __APEX_CALLSITE.is_enabled() {
                $crate::log::dispatch_record(
                    __APEX_LEVEL,
                    $target,
                    format_args!($fmt $(, $arg)*),
                    &[$($field),*],
                    file!(),
                    line!(),
                );
            }
        }
    }};
    // Field with Debug sigil: `key = ?expr, ...`
    (
        @target $target:expr,
        @level $level:expr,
        @fields [$($field:expr),*],
        $k:ident = ?$v:expr, $($rest:tt)+
    ) => {
        $crate::log::__apex_log_munch!(
            @target $target,
            @level $level,
            @fields [$($field,)* $crate::log::Field::new(stringify!($k), $crate::log::FieldValue::Debug(&$v))],
            $($rest)+
        )
    };
    // Field with Display sigil: `key = %expr, ...`
    (
        @target $target:expr,
        @level $level:expr,
        @fields [$($field:expr),*],
        $k:ident = %$v:expr, $($rest:tt)+
    ) => {
        $crate::log::__apex_log_munch!(
            @target $target,
            @level $level,
            @fields [$($field,)* $crate::log::Field::new(stringify!($k), $crate::log::FieldValue::Display(&$v))],
            $($rest)+
        )
    };
    // Plain field: `key = expr, ...`
    (
        @target $target:expr,
        @level $level:expr,
        @fields [$($field:expr),*],
        $k:ident = $v:expr, $($rest:tt)+
    ) => {
        $crate::log::__apex_log_munch!(
            @target $target,
            @level $level,
            @fields [$($field,)* $crate::log::Field::new(stringify!($k), $crate::log::FieldValue::Debug(&$v))],
            $($rest)+
        )
    };
}

/// Core event logging macro with compile-time level pruning and static callsite caching.
#[macro_export]
macro_rules! log {
    (target: $target:expr, $level:expr, $($rest:tt)+) => {
        $crate::log::__apex_log_munch!(@target $target, @level $level, @fields [], $($rest)+)
    };
    ($level:expr, $($rest:tt)+) => {
        $crate::log::__apex_log_munch!(@target module_path!(), @level $level, @fields [], $($rest)+)
    };
}

/// Emits an [`crate::log::Level::Error`] log event.
#[macro_export]
macro_rules! error {
    (target: $target:expr, $($rest:tt)+) => {
        $crate::log::log!(target: $target, $crate::log::Level::Error, $($rest)+)
    };
    ($($rest:tt)+) => {
        $crate::log::log!(target: module_path!(), $crate::log::Level::Error, $($rest)+)
    };
}

/// Emits a [`crate::log::Level::Warn`] log event.
#[macro_export]
macro_rules! warn {
    (target: $target:expr, $($rest:tt)+) => {
        $crate::log::log!(target: $target, $crate::log::Level::Warn, $($rest)+)
    };
    ($($rest:tt)+) => {
        $crate::log::log!(target: module_path!(), $crate::log::Level::Warn, $($rest)+)
    };
}

/// Emits an [`crate::log::Level::Info`] log event.
#[macro_export]
macro_rules! info {
    (target: $target:expr, $($rest:tt)+) => {
        $crate::log::log!(target: $target, $crate::log::Level::Info, $($rest)+)
    };
    ($($rest:tt)+) => {
        $crate::log::log!(target: module_path!(), $crate::log::Level::Info, $($rest)+)
    };
}

/// Emits a [`crate::log::Level::Debug`] log event.
#[macro_export]
macro_rules! debug {
    (target: $target:expr, $($rest:tt)+) => {
        $crate::log::log!(target: $target, $crate::log::Level::Debug, $($rest)+)
    };
    ($($rest:tt)+) => {
        $crate::log::log!(target: module_path!(), $crate::log::Level::Debug, $($rest)+)
    };
}

/// Emits a [`crate::log::Level::Trace`] log event.
#[macro_export]
macro_rules! trace {
    (target: $target:expr, $($rest:tt)+) => {
        $crate::log::log!(target: $target, $crate::log::Level::Trace, $($rest)+)
    };
    ($($rest:tt)+) => {
        $crate::log::log!(target: module_path!(), $crate::log::Level::Trace, $($rest)+)
    };
}

/// Creates a hierarchical [`crate::log::Span`] with optional explicit `trace_id` propagation and
/// structured key-value fields emitted on span close.
#[macro_export]
macro_rules! span {
    ($level:expr, $name:expr, trace_id = $trace_id:expr $(,)?) => {
        $crate::log::Span::with_trace_id($level, $name, $name, $trace_id, file!(), line!())
    };
    ($level:expr, $name:expr $(, $k:ident = $v:expr)* $(,)?) => {{
        let mut __apex_span = $crate::log::Span::new($level, $name, $name, file!(), line!());
        $(
            if __apex_span.is_enabled() {
                __apex_span = __apex_span.with_field(stringify!($k), format_args!("{}", $v));
            }
        )*
        __apex_span
    }};
}
