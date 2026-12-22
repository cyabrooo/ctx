/** Routing without a tree: every route is one compiled pattern. */
export namespace Routing {
  export interface Hit<T> {
    handler: T;
    params: Record<string, string>;
  }

  export class StaticRouter<T> {
    private readonly table = new Map<string, T>();

    add(path: string, handler: T): void {
      this.table.set(path, handler);
    }

    match(path: string): Hit<T> | undefined {
      const handler = this.table.get(path);
      return handler === undefined ? undefined : { handler, params: {} };
    }
  }

  // Order matters: the first route that fits wins.
  export class PatternRouter<T> {
    private readonly routes: { method: string; source: string; names: string[]; handler: T }[] = [];
    private compiled: RegExp[] = [];

    add(method: string, path: string, handler: T): void {
      const names: string[] = [];
      const source = path
        .split("/")
        .map((part) => {
          if (part === "*") {
            return ".*";
          }
          if (part.startsWith(":")) {
            names.push(part.slice(1));
            return "([^/]+)";
          }
          return part.replace(/[.+?^${}()|[\]\\]/g, "\\$&");
        })
        .join("/");
      this.routes.push({ method, source, names, handler });
      this.compiled = [];
    }

    match(method: string, path: string): { handler: T; params: Record<string, string> } | undefined {
      if (this.compiled.length === 0) {
        this.compiled = this.routes.map((r) => new RegExp(`^${r.source}/?$`));
      }
      for (let i = 0; i < this.routes.length; i++) {
        const route = this.routes[i];
        if (route.method !== method && route.method !== "ALL") {
          continue;
        }
        const found = this.compiled[i].exec(path);
        if (found) {
          const params: Record<string, string> = {};
          route.names.forEach((name, n) => {
            params[name] = found[n];
          });
          return { handler: route.handler, params };
        }
      }
      return undefined;
    }

    get size(): number {
      return this.routes.length;
    }
  }

  export class RouteTable {
    private readonly lines: string[] = [];

    describe(method: string, path: string): void {
      this.lines.push(`${method.padEnd(7)} ${path}`);
    }

    toString(): string {
      return this.lines.join("\n");
    }
  }
}
