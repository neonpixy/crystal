/// <reference types="@webgpu/types" />

// Shader file imports — loaded as text by esbuild wgsl-raw plugin
declare module '*.wgsl' {
  const content: string;
  export default content;
}

declare module '*.glsl' {
  const content: string;
  export default content;
}
