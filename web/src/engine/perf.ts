// Rolling frame-time sampler. Records the last WINDOW frame durations and
// exposes fps / avgMs / maxMs derived from them. Cheap: one Float64Array write
// per frame, one full-window scan on read (called only when stats are visible).

const WINDOW = 60;

export class PerfSampler {
  private times = new Float64Array(WINDOW);
  private head = 0;
  private count = 0;

  record(dtMs: number): void {
    this.times[this.head] = dtMs;
    this.head = (this.head + 1) % WINDOW;
    if (this.count < WINDOW) this.count++;
  }

  get fps(): number {
    const avg = this.avgMs;
    return avg > 0 ? 1000 / avg : 0;
  }

  get avgMs(): number {
    if (this.count === 0) return 0;
    let sum = 0;
    for (let i = 0; i < this.count; i++) sum += this.times[i] ?? 0;
    return sum / this.count;
  }

  get maxMs(): number {
    let max = 0;
    for (let i = 0; i < this.count; i++) {
      const t = this.times[i] ?? 0;
      if (t > max) max = t;
    }
    return max;
  }
}
