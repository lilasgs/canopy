interface BadgeProps {
  variant: 'success' | 'warning' | 'danger' | 'info' | 'neutral';
  children: React.ReactNode;
}

const variants = {
  success: 'bg-canopy-600/15 text-canopy-400 border-canopy-600/30',
  warning: 'bg-amber-600/15 text-amber-400 border-amber-600/30',
  danger: 'bg-red-600/15 text-red-400 border-red-600/30',
  info: 'bg-blue-600/15 text-blue-400 border-blue-600/30',
  neutral: 'bg-slate-600/15 text-slate-400 border-slate-600/30',
};

export default function Badge({ variant, children }: BadgeProps) {
  return (
    <span className={`inline-flex items-center rounded-md border px-2 py-0.5 text-xs font-medium ${variants[variant]}`}>
      {children}
    </span>
  );
}
