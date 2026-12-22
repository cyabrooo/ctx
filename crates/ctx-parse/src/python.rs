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
    dispatch(w, n);
    w.depth -= 1;
}

fn dispatch(w: &mut Walker, n: Node) {
    match n.kind() {
        "comment" => w.scan_invariants(n),
        "string" => {
            if n.parent().is_some_and(|p| p.kind() == "expression_statement") {
                w.scan_invariants(n);
            }
            children(w, n); // f-string interpolations
        }
        "decorated_definition" => {
            let mut c = n.walk();
            for d in n.named_children(&mut c).filter(|d| d.kind() == "decorator") {
                children(w, d);
            }
            if let Some(inner) = n.child_by_field_name("definition") {
                definition(w, inner, n);
            }
        }
        "function_definition" | "class_definition" => definition(w, n, n),
        "import_statement" => {
            let mut c = n.walk();
            for name in n.children_by_field_name("name", &mut c) {
                if name.kind() == "aliased_import" {
                    let module = field(w, name, "name");
                    w.import(field(w, name, "alias"), module, "*", n, None);
                } else {
                    // `import a.b` binds `a`, but calls read `a.b.f()`; keep the full path.
                    let module = w.text(name);
                    w.import(module, module, "*", n, None);
                }
            }
        }
        "import_from_statement" => {
            let module = field(w, n, "module_name");
            let mut c = n.walk();
            for name in n.children_by_field_name("name", &mut c) {
                if name.kind() == "aliased_import" {
                    let local = field(w, name, "alias");
                    w.import(local, module, field(w, name, "name"), n, Some(local));
                } else {
                    let local = w.text(name);
                    w.import(local, module, local, n, Some(local));
                }
            }
            let mut c = n.walk();
            if n.named_children(&mut c).any(|x| x.kind() == "wildcard_import") {
                w.import("", module, "*", n, Some("*"));
            }
        }
        "assignment" => assignment(w, n),
        "for_statement" | "for_in_clause" => {
            if let Some(l) = n.child_by_field_name("left") {
                bind_pattern(w, l);
            }
            children(w, n);
        }
        "as_pattern_target" => bind_pattern(w, n),
        "named_expression" => {
            if let Some(l) = n.child_by_field_name("name") {
                bind_pattern(w, l);
            }
            children(w, n);
        }
        "lambda" => {
            w.enter_fn();
            if let Some(p) = n.child_by_field_name("parameters") {
                parameters(w, p);
            }
            children(w, n);
            w.leave_fn();
        }
        "call" => call(w, n),
        "attribute" => {
            // `mod.CONST`: the object may name an import, the attribute never does by itself.
            if let Some(o) = n.child_by_field_name("object") {
                visit(w, o);
            }
        }
        "keyword_argument" => {
            if let Some(v) = n.child_by_field_name("value") {
                visit(w, v);
            }
        }
        "identifier" => w.mention(n),
        _ => children(w, n),
    }
}

fn definition(w: &mut Walker, n: Node, outer: Node) {
    let name = field(w, n, "name");
    let body = n.child_by_field_name("body");
    let is_class = n.kind() == "class_definition";

    if w.in_fn() {
        // Nested helpers belong to their enclosing function.
        w.bind(name, None);
        w.enter_fn();
        if let Some(p) = n.child_by_field_name("parameters") {
            parameters(w, p);
        }
        if let Some(b) = body {
            children(w, b);
        }
        w.leave_fn();
        return;
    }

    let kind = match (is_class, w.class) {
        (true, _) => DefKind::Class,
        (false, Some(_)) => DefKind::Method,
        (false, None) => DefKind::Function,
    };
    let id = w.def(outer, name, kind, body);
    let (old_scope, old_class) = (w.scope, w.class);
    w.scope = Some(id);

    if is_class {
        w.class = Some(id);
        if let Some(bases) = n.child_by_field_name("superclasses") {
            let mut c = bases.walk();
            for b in bases.named_children(&mut c) {
                match b.kind() {
                    "identifier" => w.push_ref(RefKind::Inherit, w.text(b), Recv::None, b),
                    "attribute" => {
                        let obj = field(w, b, "object").to_string();
                        w.push_ref(RefKind::Inherit, field(w, b, "attribute"), Recv::Name(obj), b);
                    }
                    _ => visit(w, b),
                }
            }
        }
        if let Some(b) = body {
            children(w, b);
        }
    } else {
        w.enter_fn();
        if let Some(p) = n.child_by_field_name("parameters") {
            parameters(w, p);
        }
        if let Some(r) = n.child_by_field_name("return_type") {
            visit(w, r);
        }
        if let Some(b) = body {
            children(w, b);
        }
        w.leave_fn();
    }
    w.scope = old_scope;
    w.class = old_class;
}

fn parameters(w: &mut Walker, n: Node) {
    let mut c = n.walk();
    for p in n.named_children(&mut c) {
        match p.kind() {
            "identifier" => w.bind(w.text(p), None),
            "default_parameter" | "typed_default_parameter" => {
                let ty = p.child_by_field_name("type");
                if let Some(name) = p.child_by_field_name("name") {
                    w.bind(w.text(name), ty.and_then(|t| type_name(w, t)));
                }
                for f in ["type", "value"] {
                    if let Some(x) = p.child_by_field_name(f) {
                        visit(w, x);
                    }
                }
            }
            "typed_parameter" => {
                let ty = p.child_by_field_name("type");
                if let Some(name) = p.named_child(0) {
                    let name = if name.kind() == "identifier" { Some(name) } else { name.named_child(0) };
                    if let Some(name) = name {
                        w.bind(w.text(name), ty.and_then(|t| type_name(w, t)));
                    }
                }
                if let Some(t) = ty {
                    visit(w, t);
                }
            }
            "list_splat_pattern" | "dictionary_splat_pattern" => {
                if let Some(name) = p.named_child(0) {
                    w.bind(w.text(name), None);
                }
            }
            _ => {}
        }
    }
}

/// Class name of a simple annotation: `Foo`, `mod.Foo`, `Optional[Foo]`, `Foo | None`, `"Foo"`.
fn type_name<'a>(w: &Walker<'a>, n: Node) -> Option<&'a str> {
    let text = w.text(n).trim().trim_matches(|c| c == '"' || c == '\'');
    let text = text.strip_prefix("Optional[").and_then(|t| t.strip_suffix(']')).unwrap_or(text);
    let text = text.strip_suffix("| None").unwrap_or(text).trim();
    let last = text.rsplit('.').next()?;
    let ok = last.starts_with(|c: char| c.is_uppercase() || c == '_')
        && last.chars().all(|c| c.is_alphanumeric() || c == '_');
    ok.then_some(last)
}

/// `Foo(...)` or `mod.Foo(...)` constructs a `Foo`, judged by the usual capitalisation.
fn constructed<'a>(w: &Walker<'a>, n: Node) -> Option<&'a str> {
    if n.kind() != "call" {
        return None;
    }
    let f = n.child_by_field_name("function")?;
    let name = match f.kind() {
        "identifier" => w.text(f),
        "attribute" => field(w, f, "attribute"),
        _ => return None,
    };
    name.trim_start_matches('_').starts_with(char::is_uppercase).then_some(name)
}

fn assignment(w: &mut Walker, n: Node) {
    let left = n.child_by_field_name("left");
    let right = n.child_by_field_name("right");
    let annotated = n.child_by_field_name("type");
    let ty = annotated.and_then(|t| type_name(w, t)).or_else(|| right.and_then(|r| constructed(w, r)));

    if let Some(l) = left {
        match l.kind() {
            "identifier" if w.in_fn() => w.bind(w.text(l), ty),
            "identifier" if w.scope.is_none() => {
                let outer = n.parent().filter(|p| p.kind() == "expression_statement").unwrap_or(n);
                let name = w.text(l);
                // Re-assignments extend nothing; the first definition is the anchor.
                if !w.facts.defs.iter().any(|d| d.symbol == name) {
                    let id = w.def(outer, name, DefKind::Var, None);
                    w.scope = Some(id);
                    for x in [annotated, right].into_iter().flatten() {
                        visit(w, x);
                    }
                    w.scope = None;
                    return;
                }
            }
            "identifier" => {
                if let Some(t) = ty {
                    w.bind_field(w.text(l), t);
                }
            }
            "attribute" => {
                if is_self(w, l.child_by_field_name("object"))
                    && let Some(t) = ty
                {
                    w.bind_field(field(w, l, "attribute"), t);
                }
                visit(w, l);
            }
            "subscript" => visit(w, l),
            _ => bind_pattern(w, l),
        }
    }
    for x in [annotated, right].into_iter().flatten() {
        visit(w, x);
    }
}

fn bind_pattern(w: &mut Walker, n: Node) {
    match n.kind() {
        "identifier" => w.bind(w.text(n), None),
        "attribute" | "subscript" => visit(w, n),
        _ => {
            let mut c = n.walk();
            for x in n.named_children(&mut c) {
                bind_pattern(w, x);
            }
        }
    }
}

fn is_self(w: &Walker, n: Option<Node>) -> bool {
    n.is_some_and(|o| o.kind() == "identifier" && matches!(w.text(o), "self" | "cls"))
}

fn call(w: &mut Walker, n: Node) {
    let args = n.child_by_field_name("arguments");
    if let Some(f) = n.child_by_field_name("function") {
        match f.kind() {
            "identifier" => {
                let name = w.text(f);
                match name {
                    "getattr" | "__import__" if !literal_target(args, name) => {
                        w.push_ref(RefKind::Dynamic, &format!("{name}(…)"), Recv::Unknown, n);
                    }
                    _ => w.call_name(name, n),
                }
            }
            "attribute" => {
                let name = field(w, f, "attribute");
                if let Some(o) = f.child_by_field_name("object") {
                    call_attribute(w, n, o, name, args);
                }
            }
            "subscript" => {
                let desc = format!("{}[…](…)", field(w, f, "value"));
                w.push_ref(RefKind::Dynamic, &one_line(&desc), Recv::Unknown, n);
                children(w, f);
            }
            "call" => {
                // `getattr(x, name)()` and factories: the inner call is recorded by itself.
                visit(w, f);
            }
            _ => visit(w, f),
        }
    }
    if let Some(a) = args {
        children(w, a);
    }
}

fn call_attribute(w: &mut Walker, n: Node, object: Node, name: &str, args: Option<Node>) {
    match object.kind() {
        "identifier" => {
            let o = w.text(object);
            if matches!(o, "self" | "cls") {
                w.push_ref(RefKind::Call, name, Recv::This, n);
            } else if o == "importlib" && name == "import_module" && !literal_target(args, name) {
                w.push_ref(RefKind::Dynamic, "importlib.import_module(…)", Recv::Unknown, n);
            } else {
                w.call_on_name(o, name, n);
                w.mention(object);
            }
        }
        "call" if object.child_by_field_name("function").is_some_and(|f| w.text(f) == "super") => {
            w.push_ref(RefKind::Call, name, Recv::Super, n);
        }
        "call" => {
            let recv = constructed(w, object).map_or(Recv::Unknown, |t| Recv::Typed(t.into()));
            w.push_ref(RefKind::Call, name, recv, n);
            visit(w, object);
        }
        "attribute" => {
            if is_self(w, object.child_by_field_name("object")) {
                w.call_on_field(field(w, object, "attribute"), name, n);
            } else {
                // `pkg.mod.f()` after `import pkg.mod`
                let dotted = w.text(object);
                let plain = dotted.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.');
                let recv = if plain { Recv::Name(dotted.to_string()) } else { Recv::Unknown };
                w.push_ref(RefKind::Call, name, recv, n);
                visit(w, object);
            }
        }
        _ => {
            w.push_ref(RefKind::Call, name, Recv::Unknown, n);
            visit(w, object);
        }
    }
}

/// Is the decisive argument of a reflective call a plain string?
fn literal_target(args: Option<Node>, func: &str) -> bool {
    let i = if func == "getattr" { 1 } else { 0 };
    args.and_then(|a| a.named_child(i)).is_some_and(|x| x.kind() == "string" && x.named_child_count() <= 3)
}

fn one_line(s: &str) -> String {
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.chars().count() > 60 { s.chars().take(59).chain(['…']).collect() } else { s }
}

fn field<'a>(w: &Walker<'a>, n: Node, name: &str) -> &'a str {
    n.child_by_field_name(name).map_or("", |c| w.text(c))
}
