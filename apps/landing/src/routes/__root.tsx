import { createRootRoute, Link, Outlet } from '@tanstack/react-router'
import { QuiltMark } from '@/components/QuiltMark'

function NotFoundPage() {
  return (
    <div className="flex min-h-screen flex-col items-center justify-center bg-[#FAF8F0] px-6 text-center text-[#0D1B2A]">
      <QuiltMark className="h-12 w-12" />
      <h1 className="mt-5 font-serif text-4xl">Page not found.</h1>
      <p className="mt-2 max-w-md text-sm text-[#475569]">
        The route you requested doesn’t exist on onquilt.com. Head back to the
        landing page or open the v0.1 protocol specification.
      </p>
      <div className="mt-6 flex items-center gap-3">
        <Link
          to="/"
          className="rounded-full bg-[#0A7CFF] px-5 py-2.5 text-sm font-semibold text-white transition hover:bg-[#0867D6]"
        >
          Back to onquilt.com
        </Link>
        <Link
          to="/spec"
          className="rounded-full border border-[#CBD5E1] bg-white px-5 py-2.5 text-sm font-semibold text-[#0D1B2A] transition hover:border-[#0A7CFF]"
        >
          Read Spec v0.1
        </Link>
      </div>
    </div>
  )
}

export const Route = createRootRoute({
  component: () => <Outlet />,
  notFoundComponent: NotFoundPage,
})
