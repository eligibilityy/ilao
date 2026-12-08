import { Action, ActionPanel, Form, copy, definePlugin, useState } from "@spotlight/api";

function Survey() {
  return (
    <Form
      title="Survey"
      actions={
        <ActionPanel>
          <Action.SubmitForm title="Send" onSubmit={(values) => copy(JSON.stringify(values))} />
        </ActionPanel>
      }
    >
      <Form.TextField id="name" title="Name" placeholder="Your name" />
      <Form.TextArea id="notes" title="Notes" defaultValue="none" />
      <Form.Dropdown id="color" title="Color" defaultValue="blue">
        <Form.Dropdown.Item value="red" title="Red" />
        <Form.Dropdown.Item value="blue" title="Blue" />
      </Form.Dropdown>
      <Form.Checkbox id="subscribe" title="Newsletter" label="Subscribe" />
      <Form.DatePicker id="when" title="When" />
      <Form.FilePicker id="files" title="Files" />
    </Form>
  );
}

function SignUp() {
  const [emailError, setEmailError] = useState<string>();
  return (
    <Form
      actions={
        <ActionPanel>
          <Action.SubmitForm
            title="Sign Up"
            onSubmit={(values) => {
              const email = String(values.email);
              if (!email.includes("@")) return setEmailError("Enter an email address");
              copy(email);
            }}
          />
        </ActionPanel>
      }
    >
      <Form.TextField id="email" title="Email" error={emailError} />
    </Form>
  );
}

function Bind() {
  return (
    <Form
      actions={
        <ActionPanel>
          <Action.SubmitForm title="Bind" onSubmit={(values) => copy(String(values.hotkey))} />
        </ActionPanel>
      }
    >
      <Form.HotkeyField id="hotkey" title="Hotkey" />
    </Form>
  );
}

function PickFolder() {
  return (
    <Form
      actions={
        <ActionPanel>
          <Action.SubmitForm title="Pick" onSubmit={(values) => copy(JSON.stringify(values.folder))} />
        </ActionPanel>
      }
    >
      <Form.FilePicker id="folder" title="Folder" folders />
    </Form>
  );
}

export default definePlugin({ commands: { survey: Survey, signup: SignUp, bind: Bind, folder: PickFolder } });
