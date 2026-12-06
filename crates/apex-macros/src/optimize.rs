//! Compile-time constant folding, unused default-property pruning, and `PatchFlags` static
//! analysis for `view!` and `style!` proc-macro lowering.

use syn::{Expr, ExprLit, Lit};

/// Vue/Slint-inspired compile-time bitmask classifying which facets of a lowered view node are
/// dynamic and require runtime diffing.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PatchFlags(u8);

impl PatchFlags {
    pub(crate) const STATIC: Self = Self(0);
    pub(crate) const TEXT: Self = Self(1 << 0);
    pub(crate) const PROPS: Self = Self(1 << 1);
    pub(crate) const CHILDREN: Self = Self(1 << 2);

    pub(crate) const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub(crate) const fn bits(self) -> u8 {
        self.0
    }
}

/// Evaluates trivial boolean literal conditions (`if true` / `if false`) at compile time so dead
/// view branches are eliminated before code generation.
pub(crate) fn fold_const_bool(expr: &Expr) -> Option<bool> {
    match expr {
        Expr::Lit(ExprLit {
            lit: Lit::Bool(b), ..
        }) => Some(b.value),
        Expr::Group(g) => fold_const_bool(&g.expr),
        Expr::Paren(p) => fold_const_bool(&p.expr),
        _ => None,
    }
}

/// Returns whether a literal property value is a proven no-op default (e.g., `gap: 0`, `radius: 0`,
/// `padding: 0`) that can be pruned from emitted builder chains without altering rendered output.
pub(crate) fn is_prunable_noop_prop(name: &str, expr: &Expr) -> bool {
    if !matches!(name, "padding" | "gap" | "radius") {
        return false;
    }
    match expr {
        Expr::Lit(ExprLit {
            lit: Lit::Int(n), ..
        }) => n.base10_parse::<i64>().ok() == Some(0),
        Expr::Lit(ExprLit {
            lit: Lit::Float(f), ..
        }) => f.base10_parse::<f64>().ok() == Some(0.0),
        _ => false,
    }
}

/// Computes compile-time [`PatchFlags`] for a node given whether its label, properties, or children
/// contain runtime expressions.
pub(crate) fn compute_patch_flags(
    dynamic_text: bool,
    dynamic_props: bool,
    dynamic_children: bool,
) -> PatchFlags {
    let mut flags = PatchFlags::STATIC;
    if dynamic_text {
        flags = flags.union(PatchFlags::TEXT);
    }
    if dynamic_props {
        flags = flags.union(PatchFlags::PROPS);
    }
    if dynamic_children {
        flags = flags.union(PatchFlags::CHILDREN);
    }
    flags
}

/// Returns whether `expr` is a compile-time constant literal rather than a dynamic runtime expression.
pub(crate) fn is_const_literal(expr: &Expr) -> bool {
    matches!(expr, Expr::Lit(_))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constant_folding_pruning_and_patch_flags_behave_deterministically() {
        let t_expr: Expr = syn::parse_quote!(true);
        let f_expr: Expr = syn::parse_quote!((false));
        let dyn_expr: Expr = syn::parse_quote!(is_open);
        assert_eq!(fold_const_bool(&t_expr), Some(true));
        assert_eq!(fold_const_bool(&f_expr), Some(false));
        assert_eq!(fold_const_bool(&dyn_expr), None);

        let zero_int: Expr = syn::parse_quote!(0);
        let zero_flt: Expr = syn::parse_quote!(0.0);
        let non_zero: Expr = syn::parse_quote!(8);
        assert!(is_prunable_noop_prop("padding", &zero_int));
        assert!(is_prunable_noop_prop("radius", &zero_flt));
        assert!(!is_prunable_noop_prop("padding", &non_zero));
        assert!(!is_prunable_noop_prop("width", &zero_int));

        assert_eq!(compute_patch_flags(false, false, false).bits(), 0);
        assert_eq!(
            compute_patch_flags(true, true, false).bits(),
            PatchFlags::TEXT.union(PatchFlags::PROPS).bits()
        );
        assert!(is_const_literal(&zero_int));
        assert!(!is_const_literal(&dyn_expr));
    }
}
