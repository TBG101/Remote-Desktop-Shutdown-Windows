import { Server, Shield, Wifi } from "lucide-react";

const TIPS = [
  { icon: Server, text: "The server is running on your PC" },
  { icon: Wifi, text: "Both devices are on the same Wi-Fi network" },
  { icon: Shield, text: "The firewall allows the app on your PC" },
];

export function ConnectionTipsCard() {
  return (
    <div className="flex w-full max-w-[380px] flex-col gap-2.5 rounded-2xl border border-border-subtle bg-surface px-4 py-3.5">
      {TIPS.map(({ icon: Icon, text }) => (
        <div className="flex items-center gap-3" key={text}>
          <Icon size={18} className="shrink-0 text-text-muted" />
          <span className="text-[13px] leading-[1.35] text-text-secondary">
            {text}
          </span>
        </div>
      ))}
    </div>
  );
}
