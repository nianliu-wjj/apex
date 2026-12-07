//! Zero-overhead logging and span macros backed by static [`crate::Callsite`] caching.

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
        const __APEX_LEVEL: $crate::Level = $level;
        if (__APEX_LEVEL as u8) <= ($crate::STATIC_MAX_LEVEL as u8) {
            static __APEX_CALLSITE: $crate::Callsite =
                $crate::Callsite::new(__APEX_LEVEL, $target, file!(), line!());
            if __APEX_CALLSITE.is_enabled() {
                $crate::dispatch_record(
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
        $crate::__apex_log_munch!(
            @target $target,
            @level $level,
            @fields [$($field,)* $crate::Field::new(stringify!($k), $crate::FieldValue::Debug(&$v))],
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
        $crate::__apex_log_munch!(
            @target $target,
            @level $level,
            @fields [$($field,)* $crate::Field::new(stringify!($k), $crate::FieldValue::Display(&$v))],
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
        $crate::__apex_log_munch!(
            @target $target,
            @level $level,
            @fields [$($field,)* $crate::Field::new(stringify!($k), $crate::FieldValue::Debug(&$v))],
            $($rest)+
        )
    };
}

/// Core event logging macro with compile-time level pruning and static callsite caching.
#[macro_export]
macro_rules! log {
    (target: $target:expr, $level:expr, $($rest:tt)+) => {
        $crate::__apex_log_munch!(@target $target, @level $level, @fields [], $($rest)+)
    };
    ($level:expr, $($rest:tt)+) => {
        $crate::__apex_log_munch!(@target module_path!(), @level $level, @fields [], $($rest)+)
    };
}

/// Emits an [`crate::Level::Error`] log event.
#[macro_export]
macro_rules! error {
    (target: $target:expr, $($rest:tt)+) => {
        $crate::log!(target: $target, $crate::Level::Error, $($rest)+)
    };
    ($($rest:tt)+) => {
        $crate::log!(target: module_path!(), $crate::Level::Error, $($rest)+)
    };
}

/// Emits a [`crate::Level::Warn`] log event.
#[macro_export]
macro_rules! warn {
    (target: $target:expr, $($rest:tt)+) => {
        $crate::log!(target: $target, $crate::Level::Warn, $($rest)+)
    };
    ($($rest:tt)+) => {
        $crate::log!(target: module_path!(), $crate::Level::Warn, $($rest)+)
    };
}

/// Emits an [`crate::Level::Info`] log event.
#[macro_export]
macro_rules! info {
    (target: $target:expr, $($rest:tt)+) => {
        $crate::log!(target: $target, $crate::Level::Info, $($rest)+)
    };
    ($($rest:tt)+) => {
        $crate::log!(target: module_path!(), $crate::Level::Info, $($rest)+)
    };
}

/// Emits a [`crate::Level::Debug`] log event.
#[macro_export]
macro_rules! debug {
    (target: $target:expr, $($rest:tt)+) => {
        $crate::log!(target: $target, $crate::Level::Debug, $($rest)+)
    };
    ($($rest:tt)+) => {
        $crate::log!(target: module_path!(), $crate::Level::Debug, $($rest)+)
    };
}

/// Emits a [`crate::Level::Trace`] log event.
#[macro_export]
macro_rules! trace {
    (target: $target:expr, $($rest:tt)+) => {
        $crate::log!(target: $target, $crate::Level::Trace, $($rest)+)
    };
    ($($rest:tt)+) => {
        $crate::log!(target: module_path!(), $crate::Level::Trace, $($rest)+)
    };
}

/// Creates a hierarchical [`crate::Span`] with optional explicit `trace_id` propagation and
/// structured key-value fields emitted on span close.
#[macro_export]
macro_rules! span {
    ($level:expr, $name:expr, trace_id = $trace_id:expr $(,)?) => {
        $crate::Span::with_trace_id($level, $name, $name, $trace_id, file!(), line!())
    };
    ($level:expr, $name:expr $(, $k:ident = $v:expr)* $(,)?) => {{
        let mut __apex_span = $crate::Span::new($level, $name, $name, file!(), line!());
        $(
            if __apex_span.is_enabled() {
                __apex_span = __apex_span.with_field(stringify!($k), format_args!("{}", $v));
            }
        )*
        __apex_span
    }};
}
