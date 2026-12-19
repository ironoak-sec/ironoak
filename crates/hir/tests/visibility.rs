//! Pure-syntax `HirVisibility` and modifier flag tests across languages.

use ironoak_hir::{HirClass, HirFile, HirFn, HirVisibility, lower_to_hir};

fn lower(lang: &'static str, source: &str) -> HirFile {
    let language = ironoak::Language::by_name(lang).expect("known language");
    let mut parser = ironoak::Parser::new(language);
    let tree = parser.parse(source).expect("parse succeeds");
    lower_to_hir(lang, &tree, source)
}

fn find_fn<'a>(file: &'a HirFile, name: &str) -> &'a HirFn {
    file.functions
        .iter()
        .find(|f| f.name == name)
        .unwrap_or_else(|| panic!("function `{name}` not found in {:?}", file.functions))
}

fn find_class<'a>(file: &'a HirFile, name: &str) -> &'a HirClass {
    file.classes
        .iter()
        .find(|c| c.name == name)
        .unwrap_or_else(|| panic!("class `{name}` not found in {:?}", file.classes))
}

fn find_method<'a>(cls: &'a HirClass, name: &str) -> &'a HirFn {
    cls.methods
        .iter()
        .find(|m| m.name == name)
        .unwrap_or_else(|| panic!("method `{name}` not found on `{}`", cls.name))
}

#[test]
fn c_and_cpp_static_and_extern_modifiers() {
    let c_file = lower(
        "c",
        r#"
static int helper(void) { return 1; }
int pub_fn(void) { return 2; }
"#,
    );
    let helper = find_fn(&c_file, "helper");
    assert!(helper.is_static);
    assert!(!helper.is_extern);
    assert_eq!(helper.visibility, HirVisibility::Unknown);

    let pub_fn = find_fn(&c_file, "pub_fn");
    assert!(!pub_fn.is_static);
    assert!(!pub_fn.is_extern);
    assert_eq!(pub_fn.visibility, HirVisibility::Unknown);

    let cpp_file = lower(
        "cpp",
        r#"
static void internal_fn() {}
extern "C" void c_api() {}
extern "C" {
    void grouped_api() {}
}
"#,
    );
    assert!(find_fn(&cpp_file, "internal_fn").is_static);
    assert!(!find_fn(&cpp_file, "internal_fn").is_extern);
    assert!(find_fn(&cpp_file, "c_api").is_extern);
    assert!(find_fn(&cpp_file, "grouped_api").is_extern);
}

#[test]
fn java_csharp_and_php_visibility_and_static() {
    let java = lower(
        "java",
        r#"
public class Service {
    public static void a() {}
    private void b() {}
    protected void c() {}
}
"#,
    );
    let jcls = find_class(&java, "Service");
    assert_eq!(jcls.visibility, HirVisibility::Public);
    assert_eq!(find_method(jcls, "a").visibility, HirVisibility::Public);
    assert!(find_method(jcls, "a").is_static);
    assert_eq!(find_method(jcls, "b").visibility, HirVisibility::Private);
    assert!(!find_method(jcls, "b").is_static);
    assert_eq!(find_method(jcls, "c").visibility, HirVisibility::Protected);

    let cs = lower(
        "csharp",
        r#"
internal class Repo {
    public static void A() {}
    private void B() {}
    protected void C() {}
    internal void D() {}
}
"#,
    );
    let ccls = find_class(&cs, "Repo");
    assert_eq!(ccls.visibility, HirVisibility::Internal);
    assert_eq!(find_method(ccls, "A").visibility, HirVisibility::Public);
    assert!(find_method(ccls, "A").is_static);
    assert_eq!(find_method(ccls, "B").visibility, HirVisibility::Private);
    assert_eq!(find_method(ccls, "C").visibility, HirVisibility::Protected);
    assert_eq!(find_method(ccls, "D").visibility, HirVisibility::Internal);

    let php = lower(
        "php_only",
        r#"
class Handler {
    public static function a() {}
    private function b() {}
    protected function c() {}
}
"#,
    );
    let pcls = find_class(&php, "Handler");
    assert_eq!(find_method(pcls, "a").visibility, HirVisibility::Public);
    assert!(find_method(pcls, "a").is_static);
    assert_eq!(find_method(pcls, "b").visibility, HirVisibility::Private);
    assert_eq!(find_method(pcls, "c").visibility, HirVisibility::Protected);
}

#[test]
fn rust_pub_pub_crate_private_and_extern() {
    let rs = lower(
        "rust",
        r#"
pub struct PubStruct;
pub(crate) struct CrateStruct;
struct PrivStruct;

pub fn pub_fn() {}
pub(crate) fn crate_fn() {}
pub extern "C" fn abi_fn() {}
fn priv_fn() {}
"#,
    );
    assert_eq!(
        find_class(&rs, "PubStruct").visibility,
        HirVisibility::Public
    );
    assert_eq!(
        find_class(&rs, "CrateStruct").visibility,
        HirVisibility::Internal
    );
    assert_eq!(
        find_class(&rs, "PrivStruct").visibility,
        HirVisibility::Unknown
    );

    assert_eq!(find_fn(&rs, "pub_fn").visibility, HirVisibility::Public);
    assert_eq!(find_fn(&rs, "crate_fn").visibility, HirVisibility::Internal);
    let abi_fn = find_fn(&rs, "abi_fn");
    assert_eq!(abi_fn.visibility, HirVisibility::Public);
    assert!(abi_fn.is_extern);
    assert_eq!(find_fn(&rs, "priv_fn").visibility, HirVisibility::Unknown);
}

#[test]
fn js_ts_exports_and_python_remains_syntactic_unknown() {
    let ts = lower(
        "typescript",
        r#"
export function exportedFn() {}
export async function exportedAsync() {}
function localFn() {}
export class NamedClass {
    public static m() {}
    private p() {}
    protected r() {}
}
export default class DefaultClass {}
export default function defaultFn() {}
"#,
    );
    assert!(find_fn(&ts, "exportedFn").is_exported);
    let ea = find_fn(&ts, "exportedAsync");
    assert!(ea.is_exported);
    assert!(ea.is_async);
    assert!(!find_fn(&ts, "localFn").is_exported);
    assert!(find_fn(&ts, "defaultFn").is_exported);

    let named = find_class(&ts, "NamedClass");
    assert!(named.is_exported);
    assert_eq!(find_method(named, "m").visibility, HirVisibility::Public);
    assert!(find_method(named, "m").is_static);
    assert_eq!(find_method(named, "p").visibility, HirVisibility::Private);
    assert_eq!(find_method(named, "r").visibility, HirVisibility::Protected);
    assert!(find_class(&ts, "DefaultClass").is_exported);

    let py = lower(
        "python",
        r#"
def _private_fn():
    pass

class _PrivateCls:
    pass
"#,
    );
    assert_eq!(
        find_fn(&py, "_private_fn").visibility,
        HirVisibility::Unknown
    );
    assert_eq!(
        find_class(&py, "_PrivateCls").visibility,
        HirVisibility::Unknown
    );
}

#[test]
fn kotlin_swift_and_ruby_flat_visibility_and_static() {
    let kt = lower(
        "kotlin",
        r#"
internal class Repo {
    public fun a() {}
    private fun b() {}
    protected fun c() {}
    internal fun d() {}
}
"#,
    );
    let kcls = find_class(&kt, "Repo");
    assert_eq!(kcls.visibility, HirVisibility::Internal);
    assert_eq!(find_method(kcls, "a").visibility, HirVisibility::Public);
    assert_eq!(find_method(kcls, "b").visibility, HirVisibility::Private);
    assert_eq!(find_method(kcls, "c").visibility, HirVisibility::Protected);
    assert_eq!(find_method(kcls, "d").visibility, HirVisibility::Internal);

    let sw = lower(
        "swift",
        r#"
public class Store {
    public static func a() {}
    private func b() {}
    internal func c() {}
}
"#,
    );
    let scls = find_class(&sw, "Store");
    assert_eq!(scls.visibility, HirVisibility::Public);
    assert_eq!(find_method(scls, "a").visibility, HirVisibility::Public);
    assert!(find_method(scls, "a").is_static);
    assert_eq!(find_method(scls, "b").visibility, HirVisibility::Private);
    assert_eq!(find_method(scls, "c").visibility, HirVisibility::Internal);

    let rb = lower(
        "ruby",
        r#"
class Worker
    def self.run
    end
    def call
    end
end
"#,
    );
    let rcls = find_class(&rb, "Worker");
    assert!(find_method(rcls, "run").is_static);
    assert!(!find_method(rcls, "call").is_static);
}
