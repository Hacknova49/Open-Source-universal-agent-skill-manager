import { useState } from "react";
import type { ViewProps } from "../../hooks/useUasm";
import type { SecurityReport, Skill } from "../../types";
import { groupFindings } from "../ui/Findings";
import { Hint } from "../ui/Hint";
import { Menu } from "../ui/Menu";
import { SkillDot } from "../ui/controls";

const LISTS = {
  attention: { label: "Need attention", empty: "Nothing needs your attention", hint: "Skills with high risk, skills that were never scanned, and skills that changed since their scan show up here." },
  medium: { label: "Medium risk", empty: "No medium-risk skills", hint: "Skills with scripts or unchecked dependencies show up here." },
  reviewed: { label: "Reviewed", empty: "No reviewed skills", hint: "Mark a skill as reviewed once you read its findings. It comes back if its files change." },
  low: { label: "Low risk", empty: "No low-risk skills", hint: "Low risk means that no rule matched, not that a skill is safe." },
};
type List = keyof typeof LISTS;

/** The most severe kinds of findings, for example "Shell commands, Hidden code". */
function reasons(report: SecurityReport) {
  const categories = [...new Set(groupFindings(report.findings).filter((finding) => finding.severity === report.riskLevel).map((finding) => finding.category))];
  return categories.slice(0, 3).join(", ") + (categories.length > 3 ? ` and ${categories.length - 3} more` : "");
}

export function SecurityView({ app, state }: ViewProps) {
  const { activeSkillIds, agentsUsing, busy, inspectAllSkills, inspectSkill, markReviewed, removeSkill, securityReports, securityStatus, setActiveSecurityReport, showFolder, statusOf, turnOffEverywhere } = app;
  const [list, setList] = useState<List>("attention");

  const items = state.skills.map((skill) => {
    const report = securityReports.find((item) => item.skillId === skill.id);
    const status = statusOf(skill.id);
    const changed = Boolean(report && status?.changed);
    const listed: List = !report || changed ? "attention" : status?.reviewed ? "reviewed" : report.riskLevel === "high" ? "attention" : report.riskLevel === "medium" ? "medium" : "low";
    // High risk that an agent can use right now is the most urgent.
    const urgency = (report?.riskLevel === "high" ? 2 : 0) + (activeSkillIds.has(skill.id) ? 1 : 0);
    return { skill, report, changed, listed, urgency };
  });
  const shown = items.filter((item) => item.listed === list).sort((left, right) => right.urgency - left.urgency || left.skill.name.localeCompare(right.skill.name));
  const outdated = items.filter((item) => !item.report || item.changed).length;

  if (state.skills.length === 0) return <div className="empty large"><strong>No skills to inspect</strong></div>;
  if (!securityStatus) return <div className="empty large"><strong>Comparing your skills with their last scan...</strong></div>;

  const describe = ({ skill, report, changed }: { skill: Skill; report?: SecurityReport; changed: boolean }) => {
    const agents = agentsUsing(skill.id).map((agent) => agent.name).join(", ");
    const what = !report ? "Never scanned" : changed ? "Files may have changed since the last scan" : reasons(report) || "No findings";
    return agents ? `${what} · On in ${agents}` : what;
  };

  return (
    <>
      <div className="metrics filters" role="group" aria-label="Show skills">
        {(Object.keys(LISTS) as List[]).map((key) => (
          <button type="button" key={key} aria-pressed={list === key} onClick={() => setList(key)}><strong>{items.filter((item) => item.listed === key).length}</strong><span>{LISTS[key].label}</span></button>
        ))}
      </div>
      <section className="panel">
        <div className="panel-heading">
          <h2>{LISTS[list].label}</h2>
          <Hint label="the inspection">Checks for suspicious instructions, credential patterns, shell commands, network references, scripts, and programs. “Low risk” means that no rule matched, not that a skill is safe. UASM does not execute skill files.</Hint>
          <button type="button" className={outdated > 0 ? "primary" : "secondary"} disabled={Boolean(busy)} onClick={inspectAllSkills}>Scan all skills</button>
        </div>
        <div className="rows">
          {shown.length === 0 && <div className="empty"><strong>{LISTS[list].empty}</strong><p>{LISTS[list].hint}</p></div>}
          {shown.map((item) => {
            const { skill, report, changed } = item;
            const inUse = agentsUsing(skill.id).length > 0;
            return (
              <div className="row" key={skill.id}>
                <SkillDot active={activeSkillIds.has(skill.id)} />
                <span className="row-text"><strong>{skill.name}</strong><small>{describe(item)}</small></span>
                {report && <span className={`tag risk-${report.riskLevel}`}>{report.riskLevel} risk</span>}
                {report && !changed
                  ? <button type="button" className="secondary" aria-label={`Findings of ${skill.name}`} onClick={() => setActiveSecurityReport(report)}>Findings</button>
                  : <button type="button" className="secondary" aria-label={`Scan ${skill.name}`} disabled={Boolean(busy)} onClick={() => inspectSkill(skill)}>Scan</button>}
                <Menu
                  label={`More actions for ${skill.name}`}
                  disabled={Boolean(busy)}
                  items={[
                    inUse && { label: "Turn off for all agents...", run: () => turnOffEverywhere(skill.id, skill.name) },
                    list === "reviewed" && { label: "No longer reviewed", run: () => markReviewed(skill.id, false) },
                    report && changed && { label: "Show the last findings", run: () => setActiveSecurityReport(report) },
                    { label: "Scan again", run: () => inspectSkill(skill) },
                    { label: "Open folder", run: () => showFolder(skill.path) },
                    { label: "Remove...", danger: true, run: () => removeSkill(skill) },
                  ].filter((entry) => entry !== undefined)}
                />
              </div>
            );
          })}
        </div>
      </section>
    </>
  );
}
