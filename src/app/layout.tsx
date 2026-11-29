import type { Metadata } from "next";
import "./globals.css";

export const metadata: Metadata = {
  title: "GravPulse",
  description:
    "Minimalist pulsing concentric rings visualizing Antigravity AI token telemetry.",
};

export default function RootLayout({
  children,
}: Readonly<{
  children: React.ReactNode;
}>) {
  return (
    <html lang="en" className="dark">
      <body className="min-h-screen w-screen bg-[#05070C] text-slate-300 antialiased">
        {children}
      </body>
    </html>
  );
}
