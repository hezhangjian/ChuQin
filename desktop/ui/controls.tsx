import {reduceMotion, Text, View, type JSX} from 'nsh';
import {
  AlertDialog,
  Button as BaseButton,
  Checkbox,
  Dialog as BaseDialog,
  Input,
  Menu,
  MenuItem,
  Select,
  TextView,
  Tooltip,
  type InputProps,
} from 'nsh/base';
import {Icon, type IconName} from './icons';

export {AlertDialog};

export function Hint(props: {text: string}) {
  return (
    <Tooltip
      class="bg-popover border border-border px-2 py-1 rounded-md shadow-md transition-opacity duration-150 motion-reduce:transition-none"
      startingClass="opacity-0"
      endingClass="opacity-0"
    >
      <Text class="text-xs text-popover-foreground">{props.text}</Text>
    </Tooltip>
  );
}

export function CheckControl(props: {
  checked: boolean;
  disabled?: boolean;
  label: string;
  onChange: (checked: boolean) => void;
  testID?: string;
}) {
  return (
    <Checkbox
      accessibilityLabel={props.label}
      testID={props.testID}
      checked={props.checked}
      disabled={props.disabled}
      onChange={(event) => props.onChange(event.checked)}
      class="w-7 h-7 items-center justify-center rounded-md hover:bg-muted disabled:opacity-40 focus-visible:ring-2 focus-visible:ring-ring"
      indicatorClass="w-[18px] h-[18px] rounded-full border border-input items-center justify-center checked:bg-primary checked:border-primary"
      indicator={
        <If when={props.checked}>
          <Icon name="check" inverse size={12} />
        </If>
      }
    />
  );
}

export function StarControl(props: {active: boolean; label: string; onPress: () => void; testID?: string}) {
  return (
    <BaseButton
      accessibilityLabel={props.label}
      testID={props.testID}
      selected={props.active}
      onPress={props.onPress}
      tooltip={<Hint text={props.label} />}
      class="w-7 h-7 items-center justify-center rounded-md hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring"
    >
      <Icon name="star" active={props.active} filled={props.active} size={16} />
    </BaseButton>
  );
}

export type Action = {
  danger?: boolean;
  disabled?: boolean;
  icon?: IconName;
  label: string;
  run: () => void;
};

export function ActionMenu(props: {actions: Action[]; label: string}) {
  return (
    <Menu
      align="end"
      popupClass="min-w-44 bg-popover border border-border rounded-lg shadow-lg p-1 transition-opacity duration-150 motion-reduce:transition-none"
      popupStartingClass="opacity-0"
      popupEndingClass="opacity-0"
      trigger={
        <View
          tooltip={<Hint text={props.label} />}
          accessibilityLabel={props.label}
          class="w-8 h-8 items-center justify-center rounded-md hover:bg-muted active:bg-accent focus-visible:ring-2 focus-visible:ring-ring"
        >
          <Icon name="more" />
        </View>
      }
    >
      <Each of={props.actions} key={(a) => a.label}>
        {(action) => (
          <MenuItem
            accessibilityLabel={action().label}
            disabled={action().disabled}
            onSelect={() => action().run()}
            class="flex-row items-center gap-2 h-8 px-3 rounded-md hover:bg-accent focus:bg-accent disabled:opacity-40"
          >
            <If when={action().icon}>
              <Icon name={action().icon!} size={15} />
            </If>
            <Text class={action().danger ? 'text-[13px] text-destructive' : 'text-[13px] text-foreground'}>
              {action().label}
            </Text>
          </MenuItem>
        )}
      </Each>
    </Menu>
  );
}

export function Button(props: {
  align?: 'start' | 'center';
  disabled?: boolean;
  icon?: IconName;
  iconOnly?: boolean;
  label?: string;
  onPress: () => void;
  selected?: boolean;
  testID?: string;
  variant?: 'primary' | 'ghost' | 'danger' | 'outline';
}) {
  return (
    <BaseButton
      accessibilityLabel={props.label}
      tooltip={props.iconOnly ? <Hint text={props.label ?? ''} /> : undefined}
      testID={props.testID}
      disabled={props.disabled}
      selected={props.selected}
      onPress={props.onPress}
      class={`flex-row items-center ${props.align === 'start' ? 'justify-start' : 'justify-center'} gap-2 h-8 ${props.iconOnly ? 'w-8 px-0' : 'px-3'} rounded-(--radius) transition-colors duration-150 motion-reduce:transition-none focus-visible:ring-2 focus-visible:ring-ring disabled:opacity-40 ${props.variant === 'primary' ? 'bg-primary active:opacity-80 hover:opacity-90' : props.variant === 'danger' ? 'bg-destructive active:opacity-80 hover:opacity-90' : props.variant === 'outline' ? 'border border-border hover:bg-muted active:bg-accent' : 'hover:bg-muted active:bg-accent selected:bg-accent'}`}
    >
      <If when={props.icon}>
        <Icon
          name={props.icon!}
          active={props.selected}
          inverse={props.variant === 'primary' || props.variant === 'danger'}
          size={16}
        />
      </If>
      <If when={props.label && !props.iconOnly}>
        <Text
          class={
            props.variant === 'primary' || props.variant === 'danger'
              ? 'text-[13px] font-medium text-primary-foreground'
              : 'text-[13px] text-foreground'
          }
        >
          {props.label}
        </Text>
      </If>
    </BaseButton>
  );
}

export function Row(props: {
  icon?: IconName;
  label: string;
  onPress: () => void;
  selected?: boolean;
  subtitle?: string;
  testID?: string;
  trailing?: JSX.Element;
}) {
  return (
    <View class="flex-row items-center">
      <BaseButton
        testID={props.testID}
        accessibilityLabel={props.label}
        selected={props.selected}
        onPress={props.onPress}
        class="flex-1 min-w-0 flex-row items-center gap-2.5 rounded-(--radius) px-2.5 py-2 hover:bg-muted active:bg-accent selected:bg-accent transition-colors duration-150 motion-reduce:transition-none focus-visible:ring-2 focus-visible:ring-ring"
      >
        <If when={props.icon}>
          <Icon name={props.icon!} active={props.selected} size={16} />
        </If>
        <View class="flex-1 min-w-0 gap-0.5">
          <Text style={{numberOfLines: 1}} class="text-[13px] text-foreground">
            {props.label}
          </Text>
          <If when={props.subtitle}>
            <Text style={{numberOfLines: 1}} class="text-[11px] text-muted-foreground">
              {props.subtitle}
            </Text>
          </If>
        </View>
      </BaseButton>
      {props.trailing}
    </View>
  );
}

export function NavButton(props: {
  active: boolean;
  badge?: number;
  icon: IconName;
  label: string;
  onPress: () => void;
}) {
  return (
    <BaseButton
      testID={`navigation:${props.label}`}
      accessibilityLabel={props.label}
      selected={props.active}
      onPress={props.onPress}
      class="items-center justify-center gap-1 h-14 w-12 rounded-(--radius) hover:bg-muted active:bg-accent selected:bg-accent transition-colors duration-150 motion-reduce:transition-none focus-visible:ring-2 focus-visible:ring-ring"
    >
      <Icon name={props.icon} active={props.active} size={20} />
      <Text class={props.active ? 'text-[11px] font-medium text-primary' : 'text-[11px] text-muted-foreground'}>
        {props.label}
      </Text>
    </BaseButton>
  );
}

export function Field(props: {
  label: string;
  multiline?: boolean;
  onChange: (v: string) => void;
  onSubmit?: () => void;
  placeholder?: string;
  readonly?: boolean;
  testID?: string;
  value: string;
}) {
  return (
    <View class="gap-1.5">
      <Text class="text-xs text-muted-foreground">{props.label}</Text>
      <Input
        accessibilityLabel={props.label}
        testID={props.testID}
        value={props.value}
        onChange={(e) => props.onChange(e.value)}
        placeholder={props.placeholder}
        multiline={props.multiline}
        readonly={props.readonly}
        onSubmit={props.onSubmit}
        autoCapitalize="none"
        autoCorrect={false}
        class={
          props.multiline
            ? 'h-24 rounded-(--radius) border border-input p-2.5 text-[13px] text-foreground bg-background focus:border-ring'
            : 'h-8 rounded-(--radius) border border-input px-2.5 text-[13px] text-foreground bg-background focus:border-ring'
        }
      />
    </View>
  );
}

export function SearchInput(props: {
  label?: string;
  onChange: (v: string) => void;
  placeholder?: string;
  ref?: InputProps['ref'];
  value: string;
}) {
  return (
    <Input
      ref={props.ref}
      accessibilityLabel={props.label ?? '全局过滤'}
      value={props.value}
      onChange={(e) => props.onChange(e.value)}
      placeholder={props.placeholder ?? '搜索待办或对话   ⌘K'}
      autoCorrect={false}
      class="h-7 rounded-(--radius) bg-muted px-3 text-xs text-foreground focus:ring-2 focus:ring-ring"
    />
  );
}

export function QuickAddInput(props: {
  onChange: (v: string) => void;
  onSubmit: () => void;
  placeholder: string;
  ref?: InputProps['ref'];
  value: string;
}) {
  return (
    <Input
      ref={props.ref}
      accessibilityLabel="快速添加待办"
      value={props.value}
      onChange={(e) => props.onChange(e.value)}
      onSubmit={props.onSubmit}
      placeholder={props.placeholder}
      autoCorrect={false}
      class="flex-1 h-9 px-2 text-[13px] text-foreground"
    />
  );
}

export function Choice(props: {
  compact?: boolean;
  items: {title: string; value: string}[];
  label: string;
  onChange: (v: string | null) => void;
  value: string | null;
}) {
  return (
    <Select
      accessibilityLabel={props.label}
      value={props.value}
      items={props.items}
      onChange={(e) => props.onChange(e.value)}
      popupClass="bg-popover border border-border rounded-(--radius) p-1 shadow-lg"
      itemClass="px-3 py-1.5 rounded-(--radius) text-[13px] text-popover-foreground focus:bg-accent selected:bg-accent"
      trigger={
        <View
          class={
            props.compact
              ? 'flex-row items-center gap-1.5 h-7 px-2 rounded-(--radius) hover:bg-muted'
              : 'flex-row items-center gap-2 h-8 px-2.5 rounded-(--radius) border border-border bg-background'
          }
        >
          <Text class="flex-1 text-[13px] text-foreground" style={{numberOfLines: 1}}>
            {props.items.find((i) => i.value === props.value)?.title ?? props.label}
          </Text>
          <Icon name="down" size={14} />
        </View>
      }
    />
  );
}

export function Modal(props: {children?: JSX.Element; close: () => void; title: string}) {
  return (
    <BaseDialog
      open
      animation={reduceMotion() ? 'none' : 'fade'}
      onCancel={props.close}
      closeOnBackdropPress={false}
      class="w-[520px] max-w-full max-h-full bg-popover rounded-xl border border-border p-6 gap-4 shadow-xl"
      backdropClass="bg-foreground/20 items-center justify-center p-6"
    >
      <View class="flex-row items-center gap-4">
        <Text class="flex-1 text-base font-semibold text-foreground">{props.title}</Text>
        <Button label="关闭" icon="close" iconOnly onPress={props.close} />
      </View>
      {props.children}
    </BaseDialog>
  );
}

export function Markdown(props: {text: string}) {
  return <TextView markdown={props.text} selectable class="text-foreground" codeBlockActions={[{id: 'copy'}]} />;
}

export function ComposerInput(props: {
  onChange: (v: string) => void;
  ref?: InputProps['ref'];
  send: () => void;
  value: string;
}) {
  return (
    <Input
      ref={props.ref}
      accessibilityLabel="消息"
      value={props.value}
      onChange={(e) => props.onChange(e.value)}
      multiline
      submitBehavior="submit"
      onSubmit={props.send}
      placeholder="输入任务或问题，结合当前目录一起推进…"
      autoCapitalize="none"
      class="h-20 text-sm text-foreground px-1 py-2.5"
    />
  );
}

export function Suggestion(props: {
  detail: string;
  disabled?: boolean;
  icon: IconName;
  press: () => void;
  title: string;
}) {
  return (
    <BaseButton
      accessibilityLabel={props.title}
      disabled={props.disabled}
      onPress={props.press}
      class="flex-1 min-w-0 p-3.5 gap-2 border border-border rounded-xl hover:bg-muted active:bg-accent disabled:opacity-50 transition-colors duration-150 motion-reduce:transition-none focus-visible:ring-2 focus-visible:ring-ring"
    >
      <Icon name={props.icon} size={17} />
      <View class="gap-0.5">
        <Text class="text-[13px] font-medium text-foreground">{props.title}</Text>
        <Text class="text-xs text-muted-foreground">{props.detail}</Text>
      </View>
    </BaseButton>
  );
}

export function Empty(props: {children?: JSX.Element; text: string; title: string}) {
  return (
    <View class="flex-1 items-center justify-center p-8 gap-3">
      <Text class="text-base font-semibold text-foreground">{props.title}</Text>
      <Text class="text-[13px] text-muted-foreground">{props.text}</Text>
      {props.children}
    </View>
  );
}
