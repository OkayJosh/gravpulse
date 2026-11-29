import type { NextConfig } from "next";
import { PHASE_PRODUCTION_BUILD } from "next/constants";

export default function nextConfig(phase: string): NextConfig {
  return {
    output: "export",
    distDir: phase === PHASE_PRODUCTION_BUILD ? ".next-build" : ".next",
    images: {
      unoptimized: true,
    },
  };
}
