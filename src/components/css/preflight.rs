//! Tailwind-compatible Preflight base reset for web hosts.

/// Preflight reset CSS (box sizing, margins, form inheritance, media blocks).
pub const PREFLIGHT_CSS: &str = "\
*,::before,::after{box-sizing:border-box;border-width:0;border-style:solid;border-color:currentColor}\n\
html{line-height:1.5;-webkit-text-size-adjust:100%;tab-size:4}\n\
body{margin:0;line-height:inherit}\n\
hr{height:0;color:inherit;border-top-width:1px}\n\
abbr:where([title]){text-decoration:underline dotted}\n\
h1,h2,h3,h4,h5,h6{font-size:inherit;font-weight:inherit}\n\
a{color:inherit;text-decoration:inherit}\n\
b,strong{font-weight:bolder}\n\
code,kbd,samp,pre{font-family:ui-monospace,SFMono-Regular,Menlo,Monaco,Consolas,monospace;font-size:1em}\n\
small{font-size:80%}\n\
sub,sup{font-size:75%;line-height:0;position:relative;vertical-align:baseline}\n\
sub{bottom:-.25em}\n\
sup{top:-.5em}\n\
table{text-indent:0;border-color:inherit;border-collapse:collapse}\n\
button,input,optgroup,select,textarea{font-family:inherit;font-size:100%;font-weight:inherit;line-height:inherit;color:inherit;margin:0;padding:0}\n\
button,select{text-transform:none}\n\
button,[type='button'],[type='reset'],[type='submit']{-webkit-appearance:button;background-color:transparent;background-image:none}\n\
:-moz-focusring{outline:auto}\n\
:-moz-ui-invalid{box-shadow:none}\n\
progress{vertical-align:baseline}\n\
::-webkit-inner-spin-button,::-webkit-outer-spin-button{height:auto}\n\
[type='search']{-webkit-appearance:textfield;outline-offset:-2px}\n\
::-webkit-search-decoration{-webkit-appearance:none}\n\
::-webkit-file-upload-button{-webkit-appearance:button;font:inherit}\n\
summary{display:list-item}\n\
blockquote,dl,dd,h1,h2,h3,h4,h5,h6,figure,p,pre{margin:0}\n\
fieldset{margin:0;padding:0}\n\
legend{padding:0}\n\
ol,ul,menu{list-style:none;margin:0;padding:0}\n\
dialog{padding:0}\n\
textarea{resize:vertical}\n\
input::placeholder,textarea::placeholder{opacity:1;color:#9ca3af}\n\
button,[role='button']{cursor:pointer}\n\
:disabled{cursor:default}\n\
img,svg,video,canvas,audio,iframe,embed,object{display:block;vertical-align:middle}\n\
img,video{max-width:100%;height:auto}\n\
[hidden]{display:none}\n";

/// Returns the Preflight reset stylesheet.
#[must_use]
pub const fn preflight_css() -> &'static str {
    PREFLIGHT_CSS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preflight_covers_reset_categories() {
        for needle in [
            "box-sizing:border-box",
            "button,input,optgroup,select,textarea{font-family:inherit",
            "ol,ul,menu{list-style:none",
            "img,svg,video,canvas",
            "[hidden]{display:none}",
        ] {
            assert!(PREFLIGHT_CSS.contains(needle), "missing {needle}");
        }
    }
}
