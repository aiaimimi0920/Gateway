// Serve the already built management UI at the same mount point as Gateway.
export default {
  output: { distPath: { root: "dist/web" } },
  server: { base: "/ui", strictPort: true },
};
