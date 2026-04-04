import { useLocation, Link } from 'react-router-dom';
import { ChevronRight } from 'lucide-react';

function buildBreadcrumbs(pathname: string) {
  const segments = pathname.split('/').filter(Boolean);
  const crumbs: { label: string; path: string }[] = [];
  let current = '';
  for (const seg of segments) {
    current += `/${seg}`;
    const label = seg.charAt(0).toUpperCase() + seg.slice(1);
    crumbs.push({ label, path: current });
  }
  return crumbs;
}

export default function TopBar() {
  const location = useLocation();
  const crumbs = buildBreadcrumbs(location.pathname);

  return (
    <header className="sticky top-0 z-20 flex h-16 items-center border-b border-slate-700/50 bg-slate-900/80 px-6 backdrop-blur-sm">
      {/* Breadcrumbs */}
      <nav className="flex items-center gap-1.5 text-sm">
        {crumbs.map((crumb, i) => (
          <span key={crumb.path} className="flex items-center gap-1.5">
            {i > 0 && <ChevronRight className="h-3.5 w-3.5 text-slate-600" />}
            {i < crumbs.length - 1 ? (
              <Link to={crumb.path} className="text-slate-400 hover:text-slate-200 transition-colors">
                {crumb.label}
              </Link>
            ) : (
              <span className="text-slate-200 font-medium">{crumb.label}</span>
            )}
          </span>
        ))}
      </nav>
    </header>
  );
}
