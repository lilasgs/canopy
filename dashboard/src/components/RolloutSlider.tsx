import { useState, useEffect } from 'react';

interface RolloutSliderProps {
  value: number;
  onChange: (value: number) => void;
  disabled?: boolean;
}

export default function RolloutSlider({ value, onChange, disabled = false }: RolloutSliderProps) {
  const [local, setLocal] = useState(value);

  useEffect(() => {
    setLocal(value);
  }, [value]);

  return (
    <div className="space-y-2">
      <div className="flex items-center justify-between">
        <span className="text-sm text-slate-400">Rollout percentage</span>
        <span className="font-mono text-sm font-medium text-white">{local}%</span>
      </div>
      <div className="relative">
        <input
          type="range"
          min={0}
          max={100}
          step={1}
          value={local}
          onChange={(e) => setLocal(Number(e.target.value))}
          onMouseUp={() => onChange(local)}
          onTouchEnd={() => onChange(local)}
          disabled={disabled}
          className="h-2 w-full cursor-pointer appearance-none rounded-full bg-slate-700 accent-canopy-600 disabled:cursor-not-allowed disabled:opacity-50
            [&::-webkit-slider-thumb]:h-4 [&::-webkit-slider-thumb]:w-4 [&::-webkit-slider-thumb]:appearance-none [&::-webkit-slider-thumb]:rounded-full [&::-webkit-slider-thumb]:bg-canopy-500 [&::-webkit-slider-thumb]:shadow-md
            [&::-moz-range-thumb]:h-4 [&::-moz-range-thumb]:w-4 [&::-moz-range-thumb]:rounded-full [&::-moz-range-thumb]:border-0 [&::-moz-range-thumb]:bg-canopy-500"
        />
        {/* Track fill */}
        <div
          className="pointer-events-none absolute top-0 left-0 h-2 rounded-full bg-canopy-600"
          style={{ width: `${local}%` }}
        />
      </div>
      <div className="flex justify-between text-xs text-slate-600">
        <span>0%</span>
        <span>25%</span>
        <span>50%</span>
        <span>75%</span>
        <span>100%</span>
      </div>
    </div>
  );
}
