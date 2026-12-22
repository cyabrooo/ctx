use crate::walk::Walker;
use crate::{DefKind, Recv, RefKind};
use tree_sitter::Node;

pub fn extract(w: &mut Walker, root: Node) {
    children(w, root);
}

fn children(w: &mut Walker, n: Node) {
    let mut c = n.walk();
    for child in n.named_children(&mut c) {
        visit(w, child);
    }
}

fn visit(w: &mut Walker, n: Node) {
    if w.too_deep() {
        return;
    }
    w.depth += 1;
    dispatch(w, n, n);
    w.depth -= 1;
}

/// `outer` is the node whose span counts as the definition (`export …`).
fn dispatch(w: &mut Walker, n: Node, outer: Node) {
    match n.kind() {
        "comment" => w.scan_invariants(n),
        "import_statement" => import(w, n),
        "export_statement" => export(w, n),
        "ambient_declaration" => {
            let mut c = n.walk();
            for d in n.named_children(&mut c) {
                dispatch(w, d, outer);
            }
        }
        "function_declaration" | "generator_function_declaration" | "function_signature" => {
            function(w, n, outer)
        }
        "class_declaration" | "abstract_class_declaration" => class(w, n, outer),
        "interface_declaration" => plain_def(w, n, outer, DefKind::Interface),
        "type_alias_declaration" => plain_def(w, n, outer, DefKind::Type),
        "internal_module" | "module" => namespace(w, n, outer),
        // `namespace A {}` without `export` is wrapped in a statement.
        "expression_statement" if n.named_child(0).is_some_and(|c| c.kind() == "internal_module") => {
            namespace(w, n.named_child(0).unwrap(), outer)
        }
        "enum_declaration" => plain_def(w, n, outer, DefKind::Enum),
        "lexical_declaration" | "variable_declaration" => variables(w, n, outer),
        "arrow_function" | "function_expression" | "generator_function" | "method_definition" => {
            closure(w, n)
        }
        "catch_clause" => {
            if let Some(p) = n.child_by_field_name("parameter") {
                bind_pattern(w, p, None);
            }
            children(w, n);
        }
        "for_in_statement" => {
            if let Some(l) = n.child_by_field_name("left") {
                bind_pattern(w, l, None);
            }
            children(w, n);
        }
        "assignment_expression" => assignment(w, n),
        "call_expression" => call(w, n),
        "new_expression" => {
            if let Some(c) = n.child_by_field_name("constructor") {
                match c.kind() {
                    "identifier" => w.call_name(w.text(c), n),
                    "member_expression" => {
                        let object = field(w, c, "object").to_string();
                        w.push_ref(RefKind::Call, field(w, c, "property"), Recv::Name(object), n);
                    }
                    _ => {
                        w.push_ref(RefKind::Dynamic, "new (…)", Recv::Unknown, n);
                        visit(w, c);
                    }
                }
            }
            for f in ["type_arguments", "arguments"] {
                if let Some(a) = n.child_by_field_name(f) {
                    children(w, a);
                }
            }
        }
        "member_expression" => {
            if let Some(o) = n.child_by_field_name("object") {
                visit(w, o);
            }
        }
        "jsx_opening_element" | "jsx_self_closing_element" => {
            if let Some(name) = n.child_by_field_name("name")
                && name.kind() == "identifier"
                && w.text(name).starts_with(char::is_uppercase)
            {
                w.call_name(w.text(name), n);
            }
            children(w, n);
        }
        "identifier" | "type_identifier" | "shorthand_property_identifier" => w.mention(n),
        _ => children(w, n),
    }
}

fn function(w: &mut Walker, n: Node, outer: Node) {
    let name = field(w, n, "name");
    if w.in_fn() {
        w.bind(name, None);
        closure(w, n);
        return;
    }
    let id = w.def(outer, name, DefKind::Function, n.child_by_field_name("body"));
    scoped(w, id, |w| closure(w, n));
}

fn scoped(w: &mut Walker, id: u32, f: impl FnOnce(&mut Walker)) {
    let old = w.scope.replace(id);
    f(w);
    w.scope = old;
}

/// Parameters and body of anything callable, without registering a definition.
fn closure(w: &mut Walker, n: Node) {
    w.enter_fn();
    if let Some(p) = n.child_by_field_name("parameter") {
        w.bind(w.text(p), None);
    }
    if let Some(ps) = n.child_by_field_name("parameters") {
        let mut c = ps.walk();
        for p in ps.named_children(&mut c) {
            let ty = p.child_by_field_name("type");
            if let Some(pat) = p.child_by_field_name("pattern") {
                let t = ty.and_then(|t| type_name(w, t));
                bind_pattern(w, pat, t);
                // `constructor(private api: Api)` declares a field as well.
                let mut pc = p.walk();
                let is_field = p
                    .children(&mut pc)
                    .any(|m| matches!(m.kind(), "accessibility_modifier" | "readonly" | "override_modifier"));
                if let (true, Some(t)) = (is_field, t) {
                    w.bind_field(w.text(pat), t);
                }
            }
            for x in [ty, p.child_by_field_name("value")].into_iter().flatten() {
                visit(w, x);
            }
        }
    }
    for f in ["return_type", "body"] {
        if let Some(x) = n.child_by_field_name(f) {
            visit(w, x);
        }
    }
    w.leave_fn();
}

fn plain_def(w: &mut Walker, n: Node, outer: Node, kind: DefKind) {
    let name = field(w, n, "name");
    if w.in_fn() {
        w.bind(name, None);
        children(w, n);
        return;
    }
    let id = w.def(outer, name, kind, n.child_by_field_name("body"));
    scoped(w, id, |w| children(w, n));
}

fn namespace(w: &mut Walker, n: Node, outer: Node) {
    let name = n.child_by_field_name("name");
    let (Some(name), Some(body), false) = (name, n.child_by_field_name("body"), w.in_fn()) else {
        children(w, n);
        return;
    };
    if name.kind() == "string" {
        children(w, body); // `declare module "x"` describes another file
        return;
    }
    let id = w.def(outer, w.text(name), DefKind::Namespace, Some(body));
    let old_class = w.class.take();
    scoped(w, id, |w| children(w, body));
    w.class = old_class;
}

fn class(w: &mut Walker, n: Node, outer: Node) {
    let name = field(w, n, "name");
    if w.in_fn() {
        w.bind(name, None);
        children(w, n);
        return;
    }
    let body = n.child_by_field_name("body");
    let id = w.def(outer, name, DefKind::Class, body);
    let old_class = w.class.replace(id);
    scoped(w, id, |w| {
        let mut c = n.walk();
        for h in n.named_children(&mut c).filter(|h| h.kind() == "class_heritage") {
            let mut hc = h.walk();
            for clause in h.named_children(&mut hc) {
                let mut cc = clause.walk();
                for base in clause.named_children(&mut cc) {
                    let base = base.child_by_field_name("name").unwrap_or(base);
                    match base.kind() {
                        "identifier" | "type_identifier" => {
                            w.push_ref(RefKind::Inherit, w.text(base), Recv::None, base)
                        }
                        "member_expression" => {
                            let o = field(w, base, "object").to_string();
                            w.push_ref(RefKind::Inherit, field(w, base, "property"), Recv::Name(o), base);
                        }
                        _ => visit(w, base),
                    }
                }
            }
        }
        if let Some(b) = body {
            let mut c = b.walk();
            for m in b.named_children(&mut c) {
                member(w, m);
            }
        }
    });
    w.class = old_class;
}

fn member(w: &mut Walker, m: Node) {
    match m.kind() {
        "comment" => w.scan_invariants(m),
        "method_definition" => {
            let id = w.def(m, field(w, m, "name"), DefKind::Method, m.child_by_field_name("body"));
            scoped(w, id, |w| closure(w, m));
        }
        "public_field_definition" => {
            let name = field(w, m, "name");
            let ty = m.child_by_field_name("type");
            let value = m.child_by_field_name("value");
            let t = ty.and_then(|t| type_name(w, t)).or_else(|| value.and_then(|v| constructed(w, v)));
            if let Some(t) = t {
                w.bind_field(name, t);
            }
            if let Some(v) = value.filter(|v| is_function(*v)) {
                let id = w.def(m, name, DefKind::Method, v.child_by_field_name("body"));
                scoped(w, id, |w| closure(w, v));
            } else {
                for x in [ty, value].into_iter().flatten() {
                    visit(w, x);
                }
            }
        }
        _ => children(w, m),
    }
}

fn is_function(n: Node) -> bool {
    matches!(n.kind(), "arrow_function" | "function_expression" | "generator_function")
}

fn variables(w: &mut Walker, n: Node, outer: Node) {
    let mut c = n.walk();
    for d in n.named_children(&mut c).filter(|d| d.kind() == "variable_declarator") {
        let Some(name) = d.child_by_field_name("name") else { continue };
        let ty = d.child_by_field_name("type");
        let value = d.child_by_field_name("value");

        if let Some(module) = value.and_then(|v| required(w, v)) {
            if name.kind() == "identifier" {
                w.import(w.text(name), module, "*", n, None);
            } else {
                let mut pc = name.walk();
                for p in name.named_children(&mut pc) {
                    let (key, local) = match p.kind() {
                        "pair_pattern" => (field(w, p, "key"), field(w, p, "value")),
                        _ => (w.text(p), w.text(p)),
                    };
                    w.import(local, module, key, n, None);
                }
            }
            continue;
        }

        let t = ty.and_then(|t| type_name(w, t)).or_else(|| value.and_then(|v| constructed(w, v)));
        if w.in_fn() || (w.scope.is_some() && !w.in_namespace()) || name.kind() != "identifier" {
            bind_pattern(w, name, t);
            for x in [ty, value].into_iter().flatten() {
                visit(w, x);
            }
            continue;
        }
        let func = value.filter(|v| is_function(*v));
        let (kind, body) = match func {
            Some(f) => (DefKind::Function, f.child_by_field_name("body")),
            None => (DefKind::Var, None),
        };
        let span = if n.named_child_count() == 1 { outer } else { d };
        let id = w.def(span, w.text(name), kind, body);
        scoped(w, id, |w| match func {
            Some(f) => closure(w, f),
            None => {
                for x in [ty, value].into_iter().flatten() {
                    visit(w, x);
                }
            }
        });
    }
}

fn bind_pattern(w: &mut Walker, n: Node, ty: Option<&str>) {
    match n.kind() {
        "identifier" | "shorthand_property_identifier_pattern" => w.bind(w.text(n), ty),
        "pair_pattern" => {
            if let Some(v) = n.child_by_field_name("value") {
                bind_pattern(w, v, None);
            }
        }
        "assignment_pattern" | "object_assignment_pattern" => {
            if let Some(l) = n.child_by_field_name("left") {
                bind_pattern(w, l, None);
            }
            if let Some(r) = n.child_by_field_name("right") {
                visit(w, r);
            }
        }
        "object_pattern" | "array_pattern" | "rest_pattern" => {
            let mut c = n.walk();
            for x in n.named_children(&mut c) {
                bind_pattern(w, x, None);
            }
        }
        _ => {}
    }
}

/// `: Foo`, `: Foo | null`, `: Foo<T>` name the class `Foo`.
fn type_name<'a>(w: &Walker<'a>, n: Node) -> Option<&'a str> {
    let t = w.text(n).trim_start_matches(':').trim();
    let t = t.strip_suffix("| null").or_else(|| t.strip_suffix("| undefined")).unwrap_or(t).trim();
    let t = t.split('<').next()?.trim().rsplit('.').next()?;
    let ok = t.starts_with(char::is_uppercase) && t.chars().all(|c| c.is_alphanumeric() || c == '_');
    ok.then_some(t)
}

fn constructed<'a>(w: &Walker<'a>, n: Node) -> Option<&'a str> {
    let n = if n.kind() == "await_expression" { n.named_child(0)? } else { n };
    if n.kind() != "new_expression" {
        return None;
    }
    let c = n.child_by_field_name("constructor")?;
    match c.kind() {
        "identifier" => Some(w.text(c)),
        "member_expression" => Some(field(w, c, "property")),
        _ => None,
    }
}

/// Module name of `require("x")`.
fn required<'a>(w: &Walker<'a>, n: Node) -> Option<&'a str> {
    if n.kind() != "call_expression" || field(w, n, "function") != "require" {
        return None;
    }
    string(w, n.child_by_field_name("arguments")?.named_child(0)?)
}

fn string<'a>(w: &Walker<'a>, n: Node) -> Option<&'a str> {
    let plain = n.kind() == "string" || (n.kind() == "template_string" && !w.text(n).contains("${"));
    let t = w.text(n);
    (plain && t.len() >= 2).then(|| &t[1..t.len() - 1])
}

fn import(w: &mut Walker, n: Node) {
    let Some(module) = n.child_by_field_name("source").and_then(|s| string(w, s)) else { return };
    let mut c = n.walk();
    let Some(clause) = n.named_children(&mut c).find(|x| x.kind() == "import_clause") else {
        w.import("", module, "*", n, None);
        return;
    };
    let mut c = clause.walk();
    for x in clause.named_children(&mut c) {
        match x.kind() {
            "identifier" => w.import(w.text(x), module, "default", n, None),
            "namespace_import" => {
                if let Some(i) = x.named_child(0) {
                    w.import(w.text(i), module, "*", n, None);
                }
            }
            "named_imports" => {
                let mut sc = x.walk();
                for s in x.named_children(&mut sc).filter(|s| s.kind() == "import_specifier") {
                    let name = field(w, s, "name");
                    let alias = field(w, s, "alias");
                    w.import(if alias.is_empty() { name } else { alias }, module, name, n, None);
                }
            }
            _ => {}
        }
    }
}

fn export(w: &mut Walker, n: Node) {
    let source = n.child_by_field_name("source").and_then(|s| string(w, s));
    let mut c = n.walk();
    let kids: Vec<Node> = n.children(&mut c).collect();
    if let Some(module) = source {
        let mut any = false;
        for k in &kids {
            match k.kind() {
                "export_clause" => {
                    any = true;
                    let mut sc = k.walk();
                    for s in k.named_children(&mut sc).filter(|s| s.kind() == "export_specifier") {
                        let name = field(w, s, "name");
                        let alias = field(w, s, "alias");
                        let out = if alias.is_empty() { name } else { alias };
                        w.import("", module, name, n, Some(out));
                    }
                }
                "namespace_export" => {
                    any = true;
                    if let Some(i) = k.named_child(0) {
                        w.import("", module, "*", n, Some(w.text(i)));
                    }
                }
                _ => {}
            }
        }
        if !any {
            w.import("", module, "*", n, Some("*"));
        }
        return;
    }
    let is_default = kids.iter().any(|k| k.kind() == "default");
    if let Some(d) = n.child_by_field_name("declaration") {
        if is_default {
            w.facts.default_export = Some(field(w, d, "name").to_string());
        }
        dispatch(w, d, n);
        return;
    }
    if let Some(v) = n.child_by_field_name("value") {
        if v.kind() == "identifier" {
            w.facts.default_export = Some(w.text(v).to_string());
        } else {
            // Anonymous default export: give it a name so that it can be linked.
            let id = w.def(n, "default", DefKind::Function, v.child_by_field_name("body"));
            w.facts.default_export = Some("default".into());
            scoped(w, id, |w| visit(w, v));
            return;
        }
    }
    children(w, n);
}

fn assignment(w: &mut Walker, n: Node) {
    let left = n.child_by_field_name("left");
    let right = n.child_by_field_name("right");
    if let Some(l) = left
        && l.kind() == "member_expression"
    {
        let on_this = l.child_by_field_name("object").is_some_and(|o| o.kind() == "this");
        if let (true, Some(t)) = (on_this, right.and_then(|r| constructed(w, r))) {
            w.bind_field(field(w, l, "property"), t);
        }
    }
    for x in [left, right].into_iter().flatten() {
        visit(w, x);
    }
}

fn call(w: &mut Walker, n: Node) {
    let args = n.child_by_field_name("arguments");
    let Some(f) = n.child_by_field_name("function") else { return children(w, n) };

    if !w.in_fn() && test_block(w, n, f, args) {
        return;
    }
    match f.kind() {
        "identifier" => {
            let name = w.text(f);
            if name == "require" {
                match args.and_then(|a| a.named_child(0)).map(|a| string(w, a)) {
                    Some(Some(m)) => w.import("", m, "*", n, None),
                    _ => w.push_ref(RefKind::Dynamic, "require(…)", Recv::Unknown, n),
                }
            } else {
                w.call_name(name, n);
            }
        }
        "import" => match args.and_then(|a| a.named_child(0)).and_then(|a| string(w, a)) {
            Some(m) => w.import("", m, "*", n, None),
            None => w.push_ref(RefKind::Dynamic, "import(…)", Recv::Unknown, n),
        },
        "super" => w.push_ref(RefKind::Call, "constructor", Recv::Super, n),
        "member_expression" => {
            let name = field(w, f, "property");
            if let Some(o) = f.child_by_field_name("object") {
                call_member(w, n, o, name);
            }
        }
        "subscript_expression" => {
            let desc = format!("{}[…](…)", field(w, f, "object"));
            let desc: String = desc.split_whitespace().collect::<Vec<_>>().join(" ");
            let desc = if desc.chars().count() > 60 { "[…](…)".to_string() } else { desc };
            w.push_ref(RefKind::Dynamic, &desc, Recv::Unknown, n);
            children(w, f);
        }
        _ => visit(w, f),
    }
    for f in ["type_arguments", "arguments"] {
        if let Some(a) = n.child_by_field_name(f) {
            children(w, a);
        }
    }
}

fn call_member(w: &mut Walker, n: Node, object: Node, name: &str) {
    let object =
        if object.kind() == "non_null_expression" { object.named_child(0).unwrap_or(object) } else { object };
    match object.kind() {
        "this" => w.push_ref(RefKind::Call, name, Recv::This, n),
        "super" => w.push_ref(RefKind::Call, name, Recv::Super, n),
        "identifier" => {
            w.call_on_name(w.text(object), name, n);
            w.mention(object);
        }
        "member_expression" if object.child_by_field_name("object").is_some_and(|o| o.kind() == "this") => {
            w.call_on_field(field(w, object, "property"), name, n)
        }
        _ => {
            let inner = if object.kind() == "parenthesized_expression" {
                object.named_child(0).unwrap_or(object)
            } else {
                object
            };
            let recv = constructed(w, inner).map_or(Recv::Unknown, |t| Recv::Typed(t.into()));
            w.push_ref(RefKind::Call, name, recv, n);
            visit(w, object);
        }
    }
}

/// Turns `describe("a", () => { it("b", () => …) })` into the symbol `a > b`.
fn test_block(w: &mut Walker, n: Node, f: Node, args: Option<Node>) -> bool {
    let head = w.text(f).split(['.', '(']).next().unwrap_or("");
    if !matches!(head, "describe" | "it" | "test" | "suite") {
        return false;
    }
    let Some(args) = args else { return false };
    let Some(title) = args.named_child(0).and_then(|t| string(w, t)) else { return false };
    let mut c = args.walk();
    let Some(func) = args.named_children(&mut c).filter(|a| is_function(*a)).last() else {
        return false;
    };
    let outer = n.parent().filter(|p| p.kind() == "expression_statement").unwrap_or(n);
    let title: String = title.split_whitespace().collect::<Vec<_>>().join(" ");
    let id = w.def(outer, &title, DefKind::Test, func.child_by_field_name("body"));
    let body = func.child_by_field_name("body");
    scoped(w, id, |w| {
        if matches!(head, "describe" | "suite") {
            // Stay at module level so that nested tests register too.
            if let Some(b) = body {
                children(w, b);
            }
        } else {
            closure(w, func);
        }
    });
    true
}

fn field<'a>(w: &Walker<'a>, n: Node, name: &str) -> &'a str {
    n.child_by_field_name(name).map_or("", |c| w.text(c))
}
