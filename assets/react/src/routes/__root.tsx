import { useQuery, type QueryClient } from "@tanstack/react-query"
import {
  Link,
  Outlet,
  createRootRouteWithContext,
  useChildMatches,
  useLocation,
} from "@tanstack/react-router"
import {
  Crown,
  Frown,
  Gamepad2,
  Layers,
  Menu,
  Palette,
  Sparkles,
  Upload,
  Users,
  UsersRound,
} from "lucide-react"
import { useEffect, useState } from "react"
import { EmptyPanel } from "@/components/app-shell"
import { ThemeToggle } from "@/components/theme-toggle"
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover"
import { UserMenu } from "@/components/user-menu"
import { endStepStatusQueryOptions } from "@/features/end-step/end-step"
import { PlaygroupSwitcher } from "@/features/playgroups/playgroup-switcher"
import { requireUser, useCurrentUser } from "@/lib/auth"
import { cn } from "@/lib/cn"
import { crossesIsolation } from "@/lib/cross-origin-isolation"
import { useTheme } from "@/lib/theme"

/** Router context available to every route's `loader` and `beforeLoad`. */
export interface RouterContext {
  queryClient: QueryClient
}

/** Sign-in, bootstrap, and invitations are reachable without a session. */
const publicPaths = new Set(["/login", "/register", "/invite"])

/** Pages that work without an active playgroup: everything else lists its players, decks,
 * games, or stats. */
function needsPlaygroup(pathname: string) {
  return !(
    publicPaths.has(pathname) ||
    pathname === "/settings" ||
    pathname === "/admin" ||
    pathname.startsWith("/admin/")
  )
}

export const Route = createRootRouteWithContext<RouterContext>()({
  beforeLoad: async ({ context, location, preload }) => {
    if (!preload && crossesIsolation(location.pathname)) {
      window.location.assign(location.href)
      // The page is unloading; do not render the other side in the wrong document meanwhile.
      return new Promise<never>(() => {})
    }
    if (!publicPaths.has(location.pathname)) {
      await requireUser(context.queryClient, location.href)
    }
  },
  component: RootLayout,
  notFoundComponent: NotFound,
})

const navItems = [
  { to: "/games" as const, label: "Games", icon: Gamepad2, adminOnly: false },
  { to: "/players" as const, label: "Players", icon: Users, adminOnly: false },
  { to: "/decks" as const, label: "Decks", icon: Layers, adminOnly: false },
  { to: "/commanders" as const, label: "Commanders", icon: Crown, adminOnly: false },
  { to: "/colors" as const, label: "Colors", icon: Palette, adminOnly: false },
  { to: "/salt" as const, label: "Salt", icon: Frown, adminOnly: false },
  { to: "/import" as const, label: "Import", icon: Upload, adminOnly: true },
]

function navItemActive(pathname: string, to: string) {
  return pathname === to || pathname.startsWith(`${to}/`)
}

/** Webcam tables (a dark stage around live video) and the tabletop board (one device lying on
 * the table) ignore the chosen light/dark theme, so the shell omits the app header and forces
 * the dark palette (restored on leave) so portalled popovers and dialogs match too. */
function TableShell() {
  const { resolved } = useTheme()

  useEffect(() => {
    document.documentElement.dataset.theme = "dark"
    return () => {
      document.documentElement.dataset.theme = resolved
    }
  }, [resolved])

  return (
    <main className="text-base-content min-h-dvh bg-black">
      <Outlet />
    </main>
  )
}

function RootLayout() {
  const session = useCurrentUser()
  const { pathname } = useLocation()
  // Follow the rendered route, not the location: the location changes as soon as a navigation
  // starts, while the outlet keeps rendering the table until the next route is ready. Switching
  // shells early would remount the table under the app shell and rejoin (or reopen) its room.
  const showingTable = useChildMatches({
    select: (matches) =>
      matches.some(
        (match) => match.routeId === "/table/$roomId" || match.routeId === "/tabletop/play",
      ),
  })
  const [mobileMenuOpen, setMobileMenuOpen] = useState(false)

  useEffect(() => {
    setMobileMenuOpen(false)
  }, [pathname])

  const user = session.data
  const endStep = useQuery({
    ...endStepStatusQueryOptions,
    enabled: Boolean(user && user.playgroup_id !== null),
  })
  const showEndStep = Boolean(endStep.data?.active)
  const items = navItems.filter((item) => !item.adminOnly || user?.role === "admin")

  if (showingTable) return <TableShell />

  return (
    <div className="app-shell-root bg-base-100 text-base-content flex min-h-dvh flex-col">
      <header className="app-shell-header bg-base-100/95 sticky top-0 z-30 backdrop-blur">
        <div className="navbar mx-auto min-h-16 w-full max-w-7xl px-0">
          <Link
            to="/"
            className="flex min-h-11 min-w-11 shrink-0 items-center gap-3 text-2xl font-black tracking-normal"
          >
            <img src="/images/logo.svg" alt="" className="size-7 shrink-0" width={28} height={28} />
            <span className="hidden sm:inline">The Gathering</span>
          </Link>

          {/* Signed-out visitors only ever see the login/register pages, where navigation is noise. */}
          {user ? (
            <>
              <PlaygroupSwitcher className="ml-2 sm:ml-3" />
              <nav
                aria-label="Main navigation"
                className="ml-auto hidden items-center gap-1 xl:flex"
              >
                {items.map((item) => (
                  <Link
                    key={item.to}
                    to={item.to}
                    className={cn(
                      "focus-visible:ring-primary/35 rounded-full px-3 py-2 text-sm leading-5 font-bold transition-colors focus-visible:ring-2 focus-visible:outline-none",
                      navItemActive(pathname, item.to)
                        ? "text-primary-content bg-[color-mix(in_oklch,var(--color-primary),var(--color-base-100)_18%)]"
                        : "text-base-content hover:text-primary",
                    )}
                  >
                    {item.label}
                  </Link>
                ))}
                {showEndStep && (
                  <Link
                    to="/end-step"
                    className={cn(
                      "focus-visible:ring-primary/35 inline-flex shrink-0 items-center gap-1.5 rounded-full px-3 py-2 text-sm leading-5 font-bold whitespace-nowrap transition-colors focus-visible:ring-2 focus-visible:outline-none",
                      navItemActive(pathname, "/end-step")
                        ? "text-primary-content bg-[color-mix(in_oklch,var(--color-primary),var(--color-base-100)_18%)]"
                        : "text-primary bg-primary/10 hover:bg-primary/20",
                    )}
                  >
                    <Sparkles className="size-3.5 shrink-0" aria-hidden="true" />
                    End Step
                  </Link>
                )}
              </nav>

              <div className="ml-2 hidden xl:block">
                <ThemeToggle />
              </div>
              <div className="ml-auto xl:ml-2">
                <UserMenu />
              </div>

              <div className="ml-1 xl:hidden">
                <Popover open={mobileMenuOpen} onOpenChange={setMobileMenuOpen}>
                  <PopoverTrigger asChild>
                    <button
                      className="btn btn-ghost btn-square h-11 min-h-11 w-11"
                      type="button"
                      aria-label={mobileMenuOpen ? "Close navigation" : "Open navigation"}
                    >
                      <Menu className="size-7" />
                    </button>
                  </PopoverTrigger>
                  <PopoverContent align="end" sideOffset={12} className="glass-menu w-64 p-3">
                    <nav className="grid gap-1" aria-label="Site">
                      {items.map((item) => (
                        <Link
                          key={item.to}
                          to={item.to}
                          activeProps={{ className: "bg-base-200 text-primary" }}
                          className="btn btn-ghost justify-start"
                          onClick={() => setMobileMenuOpen(false)}
                        >
                          <item.icon className="size-4" />
                          {item.label}
                        </Link>
                      ))}
                      {showEndStep && (
                        <Link
                          to="/end-step"
                          activeProps={{ className: "bg-base-200 text-primary" }}
                          className="btn btn-ghost text-primary justify-start"
                          onClick={() => setMobileMenuOpen(false)}
                        >
                          <Sparkles className="size-4" />
                          End Step
                        </Link>
                      )}
                    </nav>
                    <div className="border-base-300 mt-3 flex items-center justify-end border-t pt-3">
                      <ThemeToggle onSelect={() => setMobileMenuOpen(false)} />
                    </div>
                  </PopoverContent>
                </Popover>
              </div>
            </>
          ) : (
            <div className="ml-auto">
              <ThemeToggle />
            </div>
          )}
        </div>
      </header>
      <main className="app-shell-main flex-1">
        <div className="mx-auto w-full max-w-7xl py-8 sm:py-10">
          {user && user.playgroup_id === null && needsPlaygroup(pathname) ? (
            <NoPlaygroup admin={user.role === "admin"} />
          ) : (
            <Outlet />
          )}
        </div>
      </main>
    </div>
  )
}

/** An account that belongs to no playgroup has nothing to show until it joins one. */
function NoPlaygroup({ admin }: { admin: boolean }) {
  return (
    <div className="mx-auto max-w-lg">
      <EmptyPanel
        title="You are not in a playgroup yet"
        description={
          admin
            ? "Create a playgroup or add yourself to one from the Playgroups admin page."
            : "Ask an administrator for an invite link to join one. Once you open it, this page fills in with that playgroup's players, decks, and games."
        }
        icon={<UsersRound className="size-10" aria-hidden="true" />}
        action={
          admin ? (
            <Link to="/admin/playgroups" className="btn btn-primary">
              Manage playgroups
            </Link>
          ) : undefined
        }
      />
    </div>
  )
}

function NotFound() {
  return (
    <section className="card border-base-300 bg-base-200 mx-auto max-w-md border p-10 text-center">
      <p className="text-base-content/60 font-mono text-sm">404</p>
      <h1 className="mt-2 text-2xl font-black tracking-normal">Nothing on this table</h1>
      <p className="text-base-content/70 mt-2">That page does not exist.</p>
      <Link to="/" className="btn btn-primary mt-6">
        Back to the games
      </Link>
    </section>
  )
}
