use ctx_parse::{DefKind, FileFacts, Lang, Recv, RefKind, parse};

fn def<'a>(f: &'a FileFacts, symbol: &str) -> &'a ctx_parse::Def {
    f.defs.iter().find(|d| d.symbol == symbol).unwrap_or_else(|| {
        panic!("{symbol} not in {:?}", f.defs.iter().map(|d| &d.symbol).collect::<Vec<_>>())
    })
}

fn has_ref(f: &FileFacts, scope: &str, kind: RefKind, name: &str, recv: Recv) -> bool {
    f.refs.iter().any(|r| {
        r.scope.map_or("", |s| &f.defs[s as usize].symbol) == scope
            && r.kind == kind
            && r.name == name
            && r.recv == recv
    })
}

#[test]
fn python_symbols_calls_and_types() {
    let src = r#"import os.path
from .lib import backoff as bo, Client
from .star import *

LIMIT = 3

# @invariant I-1: never negative
@cached
def retry(fn, client: Client, n=LIMIT):
    c = Client()
    c.send()
    client.close()
    fn()
    bo(n)
    getattr(c, n)()
    return os.path.join("a")

class Sub(Client):
    """Doc.
    @invariant I-2: send is idempotent
    """
    def __init__(self):
        self.inner = Client()

    def go(self):
        self.inner.send()
        self.helper()
        super().go()
        table[k]()

    def helper(self): ...
"#;
    let f = parse(Lang::Python, src).unwrap();
    assert!(!f.has_errors);
    let retry = def(&f, "retry");
    assert_eq!((retry.start, retry.end, retry.kind), (7, 16, DefKind::Function));
    assert_eq!(def(&f, "Sub.go").kind, DefKind::Method);
    assert!(def(&f, "Sub").head_end < def(&f, "Sub.__init__").start);
    assert_eq!(def(&f, "LIMIT").kind, DefKind::Var);

    let typed = || Recv::Typed("Client".into());
    assert!(has_ref(&f, "retry", RefKind::Call, "send", typed()));
    assert!(has_ref(&f, "retry", RefKind::Call, "close", typed()));
    assert!(has_ref(&f, "retry", RefKind::Call, "bo", Recv::None));
    assert!(has_ref(&f, "retry", RefKind::Dynamic, "fn(…)", Recv::Unknown));
    assert!(has_ref(&f, "retry", RefKind::Dynamic, "getattr(…)", Recv::Unknown));
    assert!(has_ref(&f, "retry", RefKind::Call, "join", Recv::Name("os.path".into())));
    assert!(has_ref(&f, "retry", RefKind::Use, "LIMIT", Recv::None));
    assert!(has_ref(&f, "Sub", RefKind::Inherit, "Client", Recv::None));
    assert!(has_ref(&f, "Sub.go", RefKind::Call, "send", typed()));
    assert!(has_ref(&f, "Sub.go", RefKind::Call, "helper", Recv::This));
    assert!(has_ref(&f, "Sub.go", RefKind::Call, "go", Recv::Super));
    assert!(has_ref(&f, "Sub.go", RefKind::Dynamic, "table[…](…)", Recv::Unknown));

    let inv: Vec<_> = f
        .invariants
        .iter()
        .map(|i| (i.id.as_str(), i.text.as_str(), f.defs[i.def.unwrap() as usize].symbol.as_str()))
        .collect();
    assert_eq!(inv, [("I-1", "never negative", "retry"), ("I-2", "send is idempotent", "Sub")]);
    assert!(f.imports.iter().any(|i| i.local == "bo" && i.module == ".lib" && i.name == "backoff"));
    assert!(f.imports.iter().any(|i| i.reexport.as_deref() == Some("*")));
}

#[test]
fn typescript_symbols_calls_and_types() {
    let src = r#"import def, { a as b, type T } from "./m";
import * as ns from './ns';
export { x as y } from "./re";
export * from "./all";
const { q } = require("./cjs");

/** @invariant I-3: factor < 1 is forbidden */
export const backoff = (factor: number) => b(factor);

export default class Svc extends Base implements Port {
  private store = new Store();
  constructor(private readonly api: Api) { super(); }
  async run(cb: () => void) {
    this.store.put(1);
    this.api.fetch();
    this.helper();
    ns.go();
    cb();
    handlers[name]();
    const w = new Worker();
    w.start();
    await import(path);
  }
  helper = () => def();
}

export interface Port { run(): void }
export enum Color { Red }
export type Id = string;
"#;
    let f = parse(Lang::TypeScript, src).unwrap();
    assert!(!f.has_errors);
    assert_eq!(f.default_export.as_deref(), Some("Svc"));
    let b = def(&f, "backoff");
    assert_eq!((b.start, b.end, b.kind), (7, 8, DefKind::Function));
    assert_eq!(def(&f, "Svc.helper").kind, DefKind::Method);
    for (s, k) in [("Port", DefKind::Interface), ("Color", DefKind::Enum), ("Id", DefKind::Type)] {
        assert_eq!(def(&f, s).kind, k);
    }
    let run = "Svc.run";
    assert!(has_ref(&f, run, RefKind::Call, "put", Recv::Typed("Store".into())));
    assert!(has_ref(&f, run, RefKind::Call, "fetch", Recv::Typed("Api".into())));
    assert!(has_ref(&f, run, RefKind::Call, "start", Recv::Typed("Worker".into())));
    assert!(has_ref(&f, run, RefKind::Call, "helper", Recv::This));
    assert!(has_ref(&f, run, RefKind::Call, "go", Recv::Name("ns".into())));
    assert!(has_ref(&f, run, RefKind::Dynamic, "cb(…)", Recv::Unknown));
    assert!(has_ref(&f, run, RefKind::Dynamic, "handlers[…](…)", Recv::Unknown));
    assert!(has_ref(&f, run, RefKind::Dynamic, "import(…)", Recv::Unknown));
    assert!(has_ref(&f, "Svc", RefKind::Inherit, "Base", Recv::None));
    assert!(has_ref(&f, "Svc", RefKind::Inherit, "Port", Recv::None));
    assert_eq!(f.invariants[0].text, "factor < 1 is forbidden");

    let imp = |l: &str| f.imports.iter().find(|i| i.local == l).unwrap();
    assert_eq!((imp("b").name.as_str(), imp("b").module.as_str()), ("a", "./m"));
    assert_eq!(imp("def").name, "default");
    assert_eq!(imp("ns").name, "*");
    assert_eq!(imp("q").module, "./cjs");
    assert!(f.imports.iter().any(|i| i.reexport.as_deref() == Some("y") && i.name == "x"));
    assert!(f.imports.iter().any(|i| i.reexport.as_deref() == Some("*") && i.module == "./all"));
}

#[test]
fn test_blocks_become_symbols() {
    let src = "describe('retry', () => {\n  const c = mk();\n  it('waits', async () => {\n    await go();\n  });\n});\n";
    let f = parse(Lang::TypeScript, src).unwrap();
    assert_eq!(def(&f, "retry > waits").kind, DefKind::Test);
    assert!(has_ref(&f, "retry > waits", RefKind::Call, "go", Recv::None));
    assert!(has_ref(&f, "retry", RefKind::Call, "mk", Recv::None));
}

#[test]
fn signature_hash_ignores_body_changes_only() {
    let p = |s: &str| parse(Lang::Python, s).unwrap().defs[0].clone();
    let (a, b, c) =
        (p("def f(x):\n    return 1\n"), p("def f(x):\n    return 2\n"), p("def f(x, y):\n    return 1\n"));
    assert_eq!(a.sig, b.sig);
    assert_ne!(a.body, b.body);
    assert_ne!(a.sig, c.sig);
}

#[test]
fn broken_and_deep_sources_do_not_panic() {
    assert!(parse(Lang::Python, "def f(:\n  (((").unwrap().has_errors);
    parse(Lang::Tsx, "export const = <div").unwrap();
    parse(Lang::Tsx, "").unwrap();
    let deep = format!("x = {}1{}\n", "(".repeat(3000), ")".repeat(3000));
    std::thread::Builder::new()
        .stack_size(32 << 20)
        .spawn(move || parse(Lang::Python, &deep).unwrap())
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn namespaces_enclose_their_members() {
    let src = "export namespace Net {\n  const LIMIT = 3;\n  export namespace Http {\n    export class Client {\n      send() { return LIMIT; }\n    }\n  }\n  export function open() { return new Client(); }\n}\nnamespace Other {\n  export class Client {}\n}\ndeclare module 'x' {\n  export function y(): void;\n}\n";
    let f = parse(Lang::TypeScript, src).unwrap();
    assert!(!f.has_errors);
    let names: Vec<(&str, DefKind)> = f.defs.iter().map(|d| (d.symbol.as_str(), d.kind)).collect();
    assert_eq!(
        names[..7],
        [
            ("Net", DefKind::Namespace),
            ("Net.LIMIT", DefKind::Var),
            ("Net.Http", DefKind::Namespace),
            ("Net.Http.Client", DefKind::Class),
            ("Net.Http.Client.send", DefKind::Method),
            ("Net.open", DefKind::Function),
            ("Other", DefKind::Namespace),
        ]
    );
    let c = def(&f, "Net.Http.Client");
    assert_eq!((c.start, c.end), (4, 6));
    assert_eq!((def(&f, "Net").start, def(&f, "Net").head_end), (1, 1));
    def(&f, "Other.Client");
    // Members see each other without a prefix, as before.
    assert!(has_ref(&f, "Net.open", RefKind::Call, "Client", Recv::None));
}
