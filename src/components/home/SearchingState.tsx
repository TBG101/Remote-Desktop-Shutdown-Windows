import { Radar } from "lucide-react";
import { ConnectionTipsCard } from "./ConnectionTipsCard";

export function SearchingState() {
  return (
    <div className="flex flex-1 flex-col items-center justify-center px-6 pb-10">
      <div
        className="relative flex h-[180px] w-[180px] items-center justify-center"
        aria-hidden="true"
      >
        <span className="animate-radar-pulse absolute inset-0 rounded-full border-2 border-primary" />
        <span
          className="animate-radar-pulse absolute inset-0 rounded-full border-2 border-primary"
          style={{ animationDelay: "-0.66s" }}
        />
        <span
          className="animate-radar-pulse absolute inset-0 rounded-full border-2 border-primary"
          style={{ animationDelay: "-1.33s" }}
        />
        <div className="relative z-1 flex h-16 w-16 items-center justify-center rounded-full bg-primary-container text-on-primary-container">
          <Radar size={30} />
        </div>
      </div>
      <h2 className="mt-5 mb-4 text-base font-semibold text-text-primary">
        Looking for devices
      </h2>
      <ConnectionTipsCard />
    </div>
  );
}
