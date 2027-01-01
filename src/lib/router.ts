import { useEffect, useState } from "react";

/**
 * A tiny hash router. A desktop app has no server, so the URL is just the
 * window's hash — but it still gives every screen an address, real back and
 * forward behaviour, and deep links like #/distros/arch.
 */
export type Route =
  | { name: "library" }
  | { name: "distros" }
  | { name: "distro"; id: string }
  | { name: "learn"; topic?: string }
  | { name: "coach" }
  | { name: "apps" }
  | { name: "packs" }
  | { name: "gpu" }
  | { name: "settings" };

export function parseRoute(hash: string): Route {
  const clean = hash.replace(/^#/, "").replace(/^\/+/, "");
  const [head, second] = clean.split("/");
  switch (head) {
    case "":
    case "library":
      return { name: "library" };
    case "distros":
      return second ? { name: "distro", id: decodeURIComponent(second) } : { name: "distros" };
    case "learn":
      return second ? { name: "learn", topic: decodeURIComponent(second) } : { name: "learn" };
    case "coach":
      return { name: "coach" };
    case "apps":
      return { name: "apps" };
    case "packs":
      return { name: "packs" };
    case "gpu":
      return { name: "gpu" };
    case "settings":
      return { name: "settings" };
    default:
      return { name: "library" };
  }
}

export function routeHref(route: Route): string {
  switch (route.name) {
    case "library":
      return "#/";
    case "distros":
      return "#/distros";
    case "distro":
      return `#/distros/${encodeURIComponent(route.id)}`;
    case "learn":
      return route.topic ? `#/learn/${encodeURIComponent(route.topic)}` : "#/learn";
    case "coach":
      return "#/coach";
    case "apps":
      return "#/apps";
    case "packs":
      return "#/packs";
    case "gpu":
      return "#/gpu";
    case "settings":
      return "#/settings";
  }
}

export function navigate(route: Route): void {
  const href = routeHref(route);
  if (window.location.hash !== href) window.location.hash = href;
}

export function useRoute(): Route {
  const [route, setRoute] = useState<Route>(() => parseRoute(window.location.hash));
  useEffect(() => {
    const onChange = () => setRoute(parseRoute(window.location.hash));
    window.addEventListener("hashchange", onChange);
    if (!window.location.hash) window.history.replaceState(null, "", "#/");
    return () => window.removeEventListener("hashchange", onChange);
  }, []);
  return route;
}
