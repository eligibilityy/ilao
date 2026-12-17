import {
  type Accessory,
  Action,
  ActionPanel,
  type ArgumentValues,
  Form,
  type FormValues,
  type Icon,
  List,
  definePlugin,
  hud,
  pop,
  setQuery,
  showToast,
  useEffect,
  useState,
} from "@ilao/api";
import { dayFromToday, dayTitle } from "./days.ts";
import {
  type Details,
  type Priority,
  type Reminder,
  type Section,
  added,
  changed,
  inSections,
  isDone,
  loadUnexpired,
  save,
} from "./reminders.ts";

const PRIORITIES: Record<Priority, { title: string; color: string }> = {
  high: { title: "High", color: "#e5484d" },
  medium: { title: "Medium", color: "#e2770b" },
  low: { title: "Low", color: "#0091ff" },
};

const OPEN: Icon = { type: "symbol", symbol: "circle", tile: false };
const DONE: Icon = { type: "symbol", symbol: "circleCheckFilled", color: "#238c57", tile: false };
const PLUS: Icon = { type: "symbol", symbol: "plus" };

function matches(reminder: Reminder, search: string): boolean {
  const title = reminder.title.toLowerCase();
  return search
    .toLowerCase()
    .split(/\s+/)
    .every((word) => title.includes(word));
}

function accessories(reminder: Reminder): Accessory[] {
  const { due, priority } = reminder;
  const shown: Accessory[] = [];
  if (priority) shown.push({ type: "tag", text: PRIORITIES[priority].title, color: PRIORITIES[priority].color });
  if (due && (isDone(reminder) || due !== dayFromToday(0))) shown.push({ type: "text", text: dayTitle(due) });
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
  const [reminders, setReminders] = useState(loadUnexpired);
  const [search, setSearch] = useState("");
  const typed = search.trim();
  useEffect(() => {
    save(reminders);
  }, []);
  const update = (change: (reminders: Reminder[]) => Reminder[]) => setReminders(save(change(loadUnexpired())));
  const add = (details: Details) => {
    update((all) => added(all, details));
    setQuery("");
    showToast({ style: "done", title: "Reminder added" });
  };
  const tick = (reminder: Reminder) => {
    const done = !isDone(reminder);
    update((all) => changed(all, reminder.id, { doneAt: done ? Date.now() : undefined }));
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
  const finished = reminders.filter(isDone).length;
  const clearDone = finished > 0 && (
    <Action
      title="Clear Done Reminders"
      style="destructive"
      icon={{ type: "symbol", symbol: "trash" }}
      shortcut={{ ctrl: true, shift: true, alt: false, key: "D" }}
      confirm={{
        title: finished === 1 ? "Clear 1 done reminder?" : `Clear ${finished} done reminders?`,
        message: finished === 1 ? "It can't be brought back." : "They can't be brought back.",
        confirmTitle: "Clear",
      }}
      onAction={() => {
        update((all) => all.filter((reminder) => !isDone(reminder)));
        showToast({ style: "done", title: "Done reminders cleared" });
      }}
    />
  );
  const shown = typed ? reminders.filter((reminder) => matches(reminder, typed)) : reminders;
  const { open, done } = inSections(shown);
  const drawn = ({ title, reminders }: Section) => (
    <List.Section key={title} title={title}>
      {reminders.map((reminder) => (
        <List.Item
          key={reminder.id}
          id={isDone(reminder) ? `done-${reminder.id}` : reminder.id}
          title={reminder.title}
          icon={isDone(reminder) ? DONE : OPEN}
          done={isDone(reminder)}
          accessories={accessories(reminder)}
          actions={
            <ActionPanel>
              <ActionPanel.Section>
                <Action
                  title={isDone(reminder) ? "Bring Back" : "Mark as Done"}
                  icon={{ type: "symbol", symbol: isDone(reminder) ? "restart" : "circleCheck" }}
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
              </ActionPanel.Section>
              <ActionPanel.Section>
                <Action
                  title="Delete Reminder"
                  style="destructive"
                  icon={{ type: "symbol", symbol: "trash" }}
                  shortcut={{ ctrl: true, shift: true, alt: false, key: "X" }}
                  confirm={{ title: `Delete "${reminder.title}"?`, confirmTitle: "Delete" }}
                  onAction={() => update((all) => all.filter((r) => r.id !== reminder.id))}
                />
                {clearDone}
              </ActionPanel.Section>
            </ActionPanel>
          }
        />
      ))}
    </List.Section>
  );

  return (
    <List onSearchTextChange={setSearch} searchBarPlaceholder="Search or add a reminder…">
      <List.EmptyView
        title="No reminders"
        description="Type one and press Enter to add it"
        actions={<ActionPanel>{addWithDetails}</ActionPanel>}
      />
      {open.map(drawn)}
      {typed && (
        <List.Section title="New">
          <List.Item
            id="add"
            title={`Add Reminder "${typed}"`}
            icon={PLUS}
            actions={
              <ActionPanel>
                <ActionPanel.Section>
                  <Action title="Add Reminder" icon={PLUS} onAction={() => add({ title: typed })} />
                  {addWithDetails}
                </ActionPanel.Section>
                <ActionPanel.Section>{clearDone}</ActionPanel.Section>
              </ActionPanel>
            }
          />
        </List.Section>
      )}
      {drawn(done)}
    </List>
  );
}

function addReminder(_query: string, typed: ArgumentValues) {
  const title = typed.title?.trim();
  if (!title) return;
  save(added(loadUnexpired(), { title }));
  hud(`Reminder added: ${title}`);
}

export default definePlugin({ commands: { reminders: Reminders, "add-reminder": addReminder } });
