import type { SecurityFinding } from "../../types";

const SEVERITIES = ["high", "medium", "low"];
const rank = (severity: string) => {
  const position = SEVERITIES.indexOf(severity);
  return position === -1 ? SEVERITIES.length : position;
};

/** One entry for each kind of finding, with the files it was found in. The most severe are first. */
export function groupFindings(findings: SecurityFinding[]) {
  const groups = new Map<string, Omit<SecurityFinding, "file" | "line"> & { files: string[] }>();
  for (const { file: path, line, ...finding } of findings) {
    const file = line ? `${path}, line ${line}` : path;
    const key = JSON.stringify([finding.severity, finding.category, finding.description]);
    const group = groups.get(key) ?? { ...finding, files: [] };
    if (!group.files.includes(file)) group.files.push(file);
    groups.set(key, group);
  }
  return [...groups.values()].sort((left, right) => rank(left.severity) - rank(right.severity));
}

export function Findings({ findings }: { findings: SecurityFinding[] }) {
  return (
    <ul className="findings">
      {groupFindings(findings).map(({ category, severity, description, files }) => (
        <li key={`${severity}-${category}-${description}`}>
          <div><strong>{category}</strong><span className={`tag risk-${severity}`}>{severity}</span></div>
          <p>{description}</p>
          {files.length === 1 ? <small>{files[0]}</small> : (
            <details className="more">
              <summary>{files.length} files</summary>
              <ul>{files.map((file) => <li key={file}>{file}</li>)}</ul>
            </details>
          )}
        </li>
      ))}
    </ul>
  );
}
