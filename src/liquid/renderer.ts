/**
 * Draws the edge, bump and drop as one flat black shape. Each part is a signed
 * distance field, and a smooth minimum blends them, which gives the necks and
 * bulges of a liquid. Coordinates are logical pixels from the canvas centre.
 */

export interface Shape {
  drop: {
    x: number;
    y: number;
    /** Zero hides the drop. */
    radius: number;
    /** Scale towards the edge and along it; 1, 1 is a circle. */
    squash: [along: number, across: number];
  };
  edge: null | {
    /** Unit vector from the edge into the screen. */
    normal: [number, number];
    /** A point on the screen edge. */
    point: [number, number];
    bump: number;
    ripple: number;
    ripplePhase: number;
  };
  /** How far apart shapes can be and still join. Zero keeps them separate. */
  blend: number;
}

const VERTEX = `
attribute vec2 position;
void main() { gl_Position = vec4(position, 0.0, 1.0); }
`;

const FRAGMENT = `
precision highp float;
uniform vec2 uCanvas;      // size in device pixels
uniform float uRatio;      // device pixels per logical pixel
uniform vec4 uDrop;        // x, y, radius
uniform vec2 uSquash;
uniform vec2 uNormal;
uniform vec2 uPoint;
uniform vec4 uEdge;        // present, bump, ripple, ripple phase
uniform float uBlend;

float smoothMin(float a, float b, float k) {
  if (k <= 0.001) return min(a, b);
  float h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0);
  return mix(b, a, h) - k * h * (1.0 - h);
}

void main() {
  vec2 p = vec2(gl_FragCoord.x, uCanvas.y - gl_FragCoord.y) / uRatio
         - uCanvas / uRatio * 0.5;
  float distance = 1e4;

  if (uDrop.z > 0.05) {
    // The squash axes follow the edge: across it and along it.
    vec2 tangent = vec2(-uNormal.y, uNormal.x);
    vec2 local = p - uDrop.xy;
    vec2 scaled = vec2(dot(local, uNormal) / uSquash.y, dot(local, tangent) / uSquash.x);
    distance = (length(scaled) - uDrop.z) * min(uSquash.x, uSquash.y);
  }

  float fromEdge = dot(p - uPoint, uNormal);
  if (uEdge.x > 0.5) {
    float t = dot(p - uPoint, vec2(-uNormal.y, uNormal.x));
    float ripple = uEdge.z * cos(abs(t) * 0.16 - uEdge.w) * exp(-pow(t / 70.0, 2.0));
    // The surface rests 2px off screen, so a flat edge draws nothing.
    float surface = fromEdge + 2.0 - ripple;
    // The bump is a round drop behind the edge, pushing out through it. Blending
    // the two gives it a dome with soft shoulders.
    float height = max(uEdge.y, 0.0);
    float dome = length(vec2(t, fromEdge - (height - 2.0 - 26.0))) - 26.0;
    surface = smoothMin(surface, dome, 16.0 * min(height / 10.0, 1.0));
    distance = smoothMin(distance, surface, uBlend);
  }

  float alpha = clamp(0.5 - distance * uRatio, 0.0, 1.0);
  // Nothing is ever drawn past the edge, where a neighbouring screen could be.
  if (uEdge.x > 0.5 && fromEdge < -0.5) alpha = 0.0;
  gl_FragColor = vec4(0.0, 0.0, 0.0, alpha);
}
`;

export class Renderer {
  private gl: WebGLRenderingContext;
  private uniforms: Record<string, WebGLUniformLocation | null> = {};

  constructor(private canvas: HTMLCanvasElement) {
    const gl = canvas.getContext("webgl", {
      premultipliedAlpha: true,
      antialias: false,
      powerPreference: "low-power",
    });
    if (!gl) throw new Error("WebGL is not available");
    this.gl = gl;
    this.build();
    // The GPU can drop the context, for example after sleep or a driver reset.
    canvas.addEventListener("webglcontextlost", (event) => event.preventDefault());
    canvas.addEventListener("webglcontextrestored", () => this.build());
  }

  private build() {
    const gl = this.gl;
    const program = gl.createProgram()!;
    for (const [type, source] of [
      [gl.VERTEX_SHADER, VERTEX],
      [gl.FRAGMENT_SHADER, FRAGMENT],
    ] as const) {
      const shader = gl.createShader(type)!;
      gl.shaderSource(shader, source);
      gl.compileShader(shader);
      gl.attachShader(program, shader);
    }
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
      throw new Error(`shader failed: ${gl.getProgramInfoLog(program)}`);
    }
    gl.useProgram(program);

    // One triangle large enough to cover the whole canvas.
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
    const position = gl.getAttribLocation(program, "position");
    gl.enableVertexAttribArray(position);
    gl.vertexAttribPointer(position, 2, gl.FLOAT, false, 0, 0);

    for (const name of [
      "uCanvas",
      "uRatio",
      "uDrop",
      "uSquash",
      "uNormal",
      "uPoint",
      "uEdge",
      "uBlend",
    ]) {
      this.uniforms[name] = gl.getUniformLocation(program, name);
    }
  }

  clear() {
    this.gl.clearColor(0, 0, 0, 0);
    this.gl.clear(this.gl.COLOR_BUFFER_BIT);
  }

  draw({ drop, edge, blend }: Shape) {
    const gl = this.gl;
    const ratio = window.devicePixelRatio;
    const width = Math.round(this.canvas.clientWidth * ratio);
    const height = Math.round(this.canvas.clientHeight * ratio);
    if (this.canvas.width !== width || this.canvas.height !== height) {
      this.canvas.width = width;
      this.canvas.height = height;
    }
    gl.viewport(0, 0, width, height);
    this.clear();
    const u = this.uniforms;
    gl.uniform2f(u.uCanvas, width, height);
    gl.uniform1f(u.uRatio, ratio);
    gl.uniform4f(u.uDrop, drop.x, drop.y, drop.radius, 0);
    gl.uniform2f(u.uSquash, drop.squash[0], drop.squash[1]);
    gl.uniform2f(u.uNormal, ...(edge?.normal ?? [1, 0]));
    gl.uniform2f(u.uPoint, ...(edge?.point ?? [0, 0]));
    gl.uniform4f(u.uEdge, edge ? 1 : 0, edge?.bump ?? 0, edge?.ripple ?? 0, edge?.ripplePhase ?? 0);
    gl.uniform1f(u.uBlend, blend);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  }
}
