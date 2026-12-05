export default function RangeInput({ min, max, value, style, ...props }) {
  const span = max - min;
  const percent = span > 0 ? ((value - min) / span) * 100 : 0;
  const fill = Math.min(100, Math.max(0, percent));

  return (
    <input
      {...props}
      type="range"
      min={min}
      max={max}
      value={value}
      style={{ ...style, "--fill": `${fill}%` }}
    />
  );
}
