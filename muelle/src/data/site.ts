export const site = {
  name: "Muelle",
  tagline: "The macOS Dock, made for Windows.",
  description:
    "Free, open-source macOS-style dock for Windows 10 and 11. Genie animations, window previews, AI usage and optional accessory battery indicators.",
  url: "https://muelle.crafter.run",
  ogImage: "/og-image.png",
  ogImageWidth: 1200,
  ogImageHeight: 630,
  twitterHandle: "@CrisOliveraDev",
  locale: "en_US",
  repository: "https://github.com/ththuan/Muelle",
  releases: "https://github.com/ththuan/Muelle/releases",
  download: "https://github.com/ththuan/Muelle/releases/latest/download/Muelle-Setup.exe",
  issues: "https://github.com/ththuan/Muelle/issues",
  // App/previews version; public download links resolve GitHub's published release.
  version: import.meta.env.PUBLIC_APP_VERSION,
  license: "MIT",
} as const;

export const author = {
  name: "Cristian Olivera Chávez",
  shortName: "Cristian Olivera",
  role: "Software Engineer",
  location: "Lima, Peru",
  id: "https://crafter.run/en/team/cristianolivera1#person",
  profile: "https://crafter.run/en/team/cristianolivera1",
  github: "https://github.com/CristianOlivera1",
  x: "https://x.com/CrisOliveraDev",
  linkedin: "https://www.linkedin.com/in/cristian-olivera-chavez",
  website: "https://cristianolivera1.github.io",
} as const;

export const organization = {
  name: "Crafter Station",
  id: "https://crafter.run/#organization",
  url: "https://crafter.run",
  github: "https://github.com/crafter-station",
  products: "https://crafter.run/en/products",
  description: "The open source community of builders in Peru and LATAM.",
} as const;
