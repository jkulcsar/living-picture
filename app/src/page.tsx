// What the page's sections share: times, the report to the server, a table of times.

export const fmt = (ms: number) => (ms < 10 ? `${ms.toFixed(1)} ms` : `${Math.round(ms)} ms`);

/** Sends a report to the server that served the page (the Mac's servers keep it; elsewhere it is refused). */
export async function send(report: object): Promise<string> {
  try {
    const r = await fetch("/__lp/report", {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify(report),
    });
    return r.ok ? "The report went to the server." : `The server didn't take the report (${r.status}).`;
  } catch (e) {
    return `The report wasn't sent: ${e}`;
  }
}

export function Timings({ ms, caption = "Time per part" }: { ms: Record<string, number>; caption?: string }) {
  return (
    <table class="timings">
      <caption>{caption}</caption>
      <tbody>
        {Object.entries(ms).map(([part, t]) => (
          <tr key={part}>
            <th>{part}</th>
            <td>{fmt(t)}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}
