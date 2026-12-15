import {
  type Accessory,
  Action,
  ActionPanel,
  Form,
  type FormValues,
  type Icon,
  List,
  definePlugin,
  hud,
  pop,
  setQuery,
  showToast,
  useState,
} from "@ilao/api";
import { dayFromToday, dayTitle } from "./days.ts";
import { type Details, type Priority, type Reminder, added, changed, inSections, load, save } from "./reminders.ts";

const PRIORITIES: Record<Priority, { title: string; color: string }> = {
  high: { title: "High", color: "#e5484d" },
  medium: { title: "Medium", color: "#e2770b" },
  low: { title: "Low", color: "#0091ff" },
};

const OPEN: Icon = { type: "symbol", symbol: "circle", color: "#8b8d98" };
const DONE: Icon = { type: "symbol", symbol: "circleCheck", color: "#30a46c" };
const PLUS: Icon = { type: "symbol", symbol: "plus" };

function matches(reminder: Reminder, search: string): boolean {
  const title = reminder.title.toLowerCase();
  return search
    .toLowerCase()
    .split(/\s+/)
    .every((word) => title.includes(word));
}

function accessories({ due, priority, doneAt }: Reminder): Accessory[] {
  const shown: Accessory[] = [];
  if (priority) shown.push({ type: "tag", text: PRIORITIES[priority].title, color: PRIORITIES[priority].color });
  if (due && (doneAt !== undefined || due !== dayFromToday(0))) shown.push({ type: "text", text: dayTitle(due) });
  return shown;
}

function detailsFrom(values: FormValues): Details {
  return {
    title: String(values.title).trim(),
    due: String(values.due) || undefined,
    priority: (String(values.priority) || undefined) as Priority | undefined,
  };
}

function ReminderForm({
  reminder,
  title,
  onSave,
}: {
  reminder?: Reminder;
  title?: string;
  onSave: (details: Details) => void;
}) {
  const [error, setError] = useState<string>();
  return (
    <Form
      title={reminder ? "Edit Reminder" : "Add Reminder"}
      actions={
        <ActionPanel>
          <Action.SubmitForm
            title={reminder ? "Save Reminder" : "Add Reminder"}
            onSubmit={(values) => {
              const details = detailsFrom(values);
              setError(details.title ? undefined : "Enter what to remember");
              if (!details.title) return;
              pop();
              onSave(details);
            }}
          />
        </ActionPanel>
      }
    >
      <Form.TextField
        id="title"
        title="Title"
        placeholder="Buy milk"
        defaultValue={reminder?.title ?? title}
        error={error}
      />
      <Form.DatePicker id="due" title="Due" defaultValue={reminder?.due} />
      <Form.Dropdown id="priority" title="Priority" defaultValue={reminder?.priority ?? ""}>
        <Form.Dropdown.Item value="" title="None" />
        {Object.entries(PRIORITIES).map(([value, { title }]) => (
          <Form.Dropdown.Item key={value} value={value} title={title} />
        ))}
      </Form.Dropdown>
    </Form>
  );
}

function Reminders() {
  const [reminders, setReminders] = useState(load);
  const [search, setSearch] = useState("");
  const typed = search.trim();
  const update = (change: (reminders: Reminder[]) => Reminder[]) => setReminders(save(change(load())));
  const add = (details: Details) => {
    update((all) => added(all, details));
    setQuery("");
    showToast({ style: "done", title: "Reminder added" });
  };
  const tick = ({ id, doneAt }: Reminder) => {
    const done = doneAt === undefined;
    update((all) => changed(all, id, { doneAt: done ? Date.now() : undefined }));
    showToast({ style: "done", title: done ? "Reminder done" : "Reminder brought back" });
  };
  const addWithDetails = (
    <Action.Push
      title="Add with Details"
      icon={PLUS}
      shortcut={{ ctrl: true, shift: false, alt: false, key: "N" }}
      target={<ReminderForm title={typed} onSave={add} />}
    />
  );
  const shown = typed ? reminders.filter((reminder) => matches(reminder, typed)) : reminders;

  return (
    <List onSearchTextChange={setSearch} searchBarPlaceholder="Search or add a reminder…">
      <List.EmptyView
        title="No reminders"
        description="Type one and press Enter to add it"
        actions={<ActionPanel>{addWithDetails}</ActionPanel>}
      />
      {inSections(shown).map(({ title, reminders }) => (
        <List.Section key={title} title={title}>
          {reminders.map((reminder) => (
            <List.Item
              key={reminder.id}
              id={reminder.doneAt === undefined ? reminder.id : `done-${reminder.id}`}
              title={reminder.title}
              icon={reminder.doneAt === undefined ? OPEN : DONE}
              accessories={accessories(reminder)}
              actions={
                <ActionPanel>
                  <Action
                    title={reminder.doneAt === undefined ? "Mark as Done" : "Bring Back"}
                    icon={{ type: "symbol", symbol: reminder.doneAt === undefined ? "circleCheck" : "restart" }}
                    onAction={() => tick(reminder)}
                  />
                  <Action.Push
                    title="Edit Reminder"
                    icon={{ type: "symbol", symbol: "pencil" }}
                    shortcut={{ ctrl: true, shift: false, alt: false, key: "E" }}
                    target={
                      <ReminderForm
                        reminder={reminder}
                        onSave={(details) => update((all) => changed(all, reminder.id, details))}
                      />
                    }
                  />
                  {addWithDetails}
                  <Action
                    title="Delete Reminder"
                    icon={{ type: "symbol", symbol: "trash" }}
                    shortcut={{ ctrl: true, shift: true, alt: false, key: "X" }}
                    confirm={{ title: `Delete "${reminder.title}"?`, confirmTitle: "Delete" }}
                    onAction={() => update((all) => all.filter((r) => r.id !== reminder.id))}
                  />
                </ActionPanel>
              }
            />
          ))}
        </List.Section>
      ))}
      {typed && (
        <List.Section title="New">
          <List.Item
            id="add"
            title={`Add Reminder "${typed}"`}
            icon={PLUS}
            actions={
              <ActionPanel>
                <Action title="Add Reminder" icon={PLUS} onAction={() => add({ title: typed })} />
                {addWithDetails}
              </ActionPanel>
            }
          />
        </List.Section>
      )}
    </List>
  );
}

function addReminder(query: string) {
  const title = query.trim();
  if (!title) return;
  save(added(load(), { title }));
  hud(`Reminder added: ${title}`);
}

export default definePlugin({ commands: { reminders: Reminders, "add-reminder": addReminder } });
